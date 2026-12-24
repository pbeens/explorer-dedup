use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::{OsStrExt, OsStringExt};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, DeleteObject, DrawTextW, EndPaint, FillRect, GetSysColor,
    GetSysColorBrush, InvalidateRect, MonitorFromRect, SelectObject, SetBkMode, SetTextColor,
    CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, COLOR_BTNFACE, COLOR_WINDOWTEXT, DEFAULT_CHARSET,
    DEFAULT_PITCH, DT_LEFT, DT_SINGLELINE, DT_VCENTER, FF_SWISS, HFONT, HGDIOBJ,
    MONITOR_DEFAULTTONULL, OUT_DEFAULT_PRECIS, PAINTSTRUCT, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetFocus, TrackMouseEvent, TME_HOVER, TRACKMOUSEEVENT, VK_RETURN,
};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW, DrawIconEx,
    FindWindowW, GetClientRect, GetMessageW, GetSystemMetrics, GetWindowRect,
    GetWindowTextLengthW, GetWindowTextW, IsIconic, IsZoomed, KillTimer, LoadCursorW, LoadImageW,
    MessageBoxW, MoveWindow, PostQuitMessage, RegisterClassW, SendMessageW, SetForegroundWindow,
    SetTimer, SetWindowPos, SetWindowTextW, ShowWindow, SystemParametersInfoW, TranslateMessage,
    BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_PUSHBUTTON, CW_USEDEFAULT, DI_NORMAL, EN_CHANGE,
    ES_AUTOHSCROLL, HICON, HMENU, HWND_NOTOPMOST, HWND_TOPMOST, ICON_BIG, ICON_SMALL, IDC_HAND,
    IDOK, IMAGE_ICON, LBN_DBLCLK, LBS_NOINTEGRALHEIGHT, LBS_NOTIFY, LB_ADDSTRING, LB_GETCURSEL,
    LB_RESETCONTENT, LB_SETCURSEL, LR_DEFAULTCOLOR, MB_ICONINFORMATION, MB_OKCANCEL, MINMAXINFO,
    MSG, SC_MINIMIZE, SM_CXICON,
    SM_CXSMICON, SM_CYICON, SM_CYSMICON, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_HIDE, SW_MINIMIZE, SW_RESTORE, SW_SHOW, SW_SHOWNOACTIVATE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, WINDOW_EX_STYLE, WINDOW_STYLE, WM_ACTIVATE, WM_COMMAND,
    WM_DESTROY, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_PAINT, WM_SETFONT, WM_SETICON, WM_SIZE, WM_SYSCOMMAND, WM_TIMER, WNDCLASSW, WS_BORDER,
    WS_CAPTION, WS_CHILD, WS_EX_CLIENTEDGE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MAXIMIZEBOX,
    WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_TABSTOP, WS_THICKFRAME, WS_VISIBLE, WS_VSCROLL,
};

use crate::dedup::ExplorerEntry;
use crate::explorer::{
    activate_window_and_tab, arrange_windows_side_by_side, combine_windows_into_tabs,
    dedup_all_now, enumerate_explorer_windows, WatchSession,
};
use crate::layout::{filter_entry_indices, format_entry_label};
use crate::startup::{self, SavedWindowBounds};
use crate::tray::SingleInstanceGuard;

const WINDOW_CLASS: &str = "ExplorerDedupeMainWindow";
const DOCK_BAR_CLASS: &str = "ExplorerDedupeDockBar";
const TIMER_ID: usize = 1;
const EM_SETCUEBANNER: u32 = 0x1501;
const WM_MOUSEHOVER: u32 = 0x02A1;

const MAIN_W: i32 = 468;
const MAIN_H: i32 = 486;
const MIN_MAIN_W: i32 = 430;
const MIN_MAIN_H: i32 = 420;
const DOCK_W: i32 = 216;
const DOCK_H: i32 = 30;

const IDC_STATUS: isize = 2000;
const IDC_RESULT: isize = 2001;
const IDC_DEDUP_NOW: isize = 2002;
const IDC_TOGGLE_PAUSE: isize = 2003;
const IDC_STARTUP_CHECK: isize = 2004;
const IDC_EXIT: isize = 2005;
const IDC_ARRANGE: isize = 2006;
const IDC_COMBINE_TABS: isize = 2007;
const IDC_SEARCH_LABEL: isize = 2008;
const IDC_SEARCH_EDIT: isize = 2009;
const IDC_REFRESH_LIST: isize = 2010;
const IDC_FOLDER_LIST: isize = 2011;
const IDC_SWITCH_TO: isize = 2012;
const IDC_COMPACT_BAR_CHECK: isize = 2013;
const IDC_COFFEE: isize = 2014;
const COFFEE_URL: &str = "https://buymeacoffee.com/pbeens";

fn app_title(paused: bool) -> String {
    let ver = env!("CARGO_PKG_VERSION");
    if paused {
        format!("explorer-dedupe v{ver} (Paused)")
    } else {
        format!("explorer-dedupe v{ver}")
    }
}

struct WindowRuntime {
    main_hwnd: HWND,
    dock_hwnd: HWND,
    status_hwnd: HWND,
    result_hwnd: HWND,
    dedup_btn_hwnd: HWND,
    arrange_btn_hwnd: HWND,
    combine_btn_hwnd: HWND,
    pause_btn_hwnd: HWND,
    exit_btn_hwnd: HWND,
    startup_chk_hwnd: HWND,
    compact_chk_hwnd: HWND,
    search_label_hwnd: HWND,
    search_edit_hwnd: HWND,
    refresh_btn_hwnd: HWND,
    folder_list_hwnd: HWND,
    switch_btn_hwnd: HWND,
    coffee_btn_hwnd: HWND,
    font: HFONT,
    icon_big: HICON,
    icon_small: HICON,
    paused: bool,
    compact_bar_mode: bool,
    busy_action: bool,
    needs_refresh: bool,
    last_bounds: Option<SavedWindowBounds>,
    entries: Vec<ExplorerEntry>,
    filtered_targets: Vec<(isize, isize, String)>,
    session: WatchSession,
}

thread_local! {
    static WINDOW_RUNTIME: RefCell<Option<WindowRuntime>> = const { RefCell::new(None) };
}

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn primary_work_area() -> RECT {
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1040,
    };
    unsafe {
        let _ = SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some(&mut rc as *mut RECT as *mut _),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        );
    }
    rc
}

/// Checks whether a saved window rectangle still intersects at least one active monitor.
fn is_bounds_on_screen(b: SavedWindowBounds) -> bool {
    let rc = RECT {
        left: b.x,
        top: b.y,
        right: b.x + b.width,
        bottom: b.y + b.height,
    };
    let hmon = unsafe { MonitorFromRect(&rc, MONITOR_DEFAULTTONULL) };
    !hmon.is_invalid()
}

fn capture_and_save_bounds(main_hwnd: HWND) {
    if unsafe { IsIconic(main_hwnd).as_bool() || IsZoomed(main_hwnd).as_bool() } {
        return;
    }
    let mut rc = RECT::default();
    if unsafe { GetWindowRect(main_hwnd, &mut rc).is_err() } {
        return;
    }
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if w < MIN_MAIN_W || h < MIN_MAIN_H {
        return;
    }
    let bounds = SavedWindowBounds {
        x: rc.left,
        y: rc.top,
        width: w,
        height: h,
    };
    WINDOW_RUNTIME.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.last_bounds = Some(bounds);
        }
    });
    let _ = startup::save_window_bounds(bounds);
}

fn position_dock_bar(dock_hwnd: HWND) {
    let rc = primary_work_area();
    let x = rc.left + 8;
    let y = rc.bottom - DOCK_H - 4;
    unsafe {
        let _ = SetWindowPos(
            dock_hwnd,
            HWND_TOPMOST,
            x,
            y,
            DOCK_W,
            DOCK_H,
            SWP_NOACTIVATE,
        );
    }
}

fn default_dock_expanded_bounds() -> SavedWindowBounds {
    let rc = primary_work_area();
    SavedWindowBounds {
        x: rc.left + 8,
        y: (rc.bottom - MAIN_H - 8).max(rc.top + 8),
        width: MAIN_W,
        height: MAIN_H,
    }
}

fn apply_main_window_bounds(main_hwnd: HWND, topmost: bool, saved: Option<SavedWindowBounds>) {
    let z = if topmost { HWND_TOPMOST } else { HWND_NOTOPMOST };
    if let Some(b) = saved.filter(|&b| is_bounds_on_screen(b)) {
        let w = b.width.max(MIN_MAIN_W);
        let h = b.height.max(MIN_MAIN_H);
        unsafe {
            let _ = SetWindowPos(main_hwnd, z, b.x, b.y, w, h, SWP_SHOWWINDOW);
        }
    } else if topmost {
        let b = default_dock_expanded_bounds();
        unsafe {
            let _ = SetWindowPos(main_hwnd, z, b.x, b.y, b.width, b.height, SWP_SHOWWINDOW);
        }
    } else {
        unsafe {
            let _ = SetWindowPos(main_hwnd, z, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE);
        }
    }
}

fn layout_child_controls(main_hwnd: HWND) {
    let mut client = RECT::default();
    if unsafe { GetClientRect(main_hwnd, &mut client).is_err() } {
        return;
    }
    let cw = (client.right - client.left).max(MIN_MAIN_W - 20);
    let ch = (client.bottom - client.top).max(MIN_MAIN_H - 40);

    let handles = WINDOW_RUNTIME.with(|cell| {
        let borrow = cell.borrow();
        let rt = borrow.as_ref()?;
        Some((
            rt.status_hwnd,
            rt.result_hwnd,
            rt.dedup_btn_hwnd,
            rt.arrange_btn_hwnd,
            rt.combine_btn_hwnd,
            rt.pause_btn_hwnd,
            rt.exit_btn_hwnd,
            rt.startup_chk_hwnd,
            rt.compact_chk_hwnd,
            rt.search_label_hwnd,
            rt.search_edit_hwnd,
            rt.refresh_btn_hwnd,
            rt.folder_list_hwnd,
            rt.switch_btn_hwnd,
            rt.coffee_btn_hwnd,
        ))
    });
    let Some((
        status_hwnd,
        result_hwnd,
        dedup_btn_hwnd,
        arrange_btn_hwnd,
        combine_btn_hwnd,
        pause_btn_hwnd,
        exit_btn_hwnd,
        startup_chk_hwnd,
        compact_chk_hwnd,
        search_label_hwnd,
        search_edit_hwnd,
        refresh_btn_hwnd,
        folder_list_hwnd,
        switch_btn_hwnd,
        coffee_btn_hwnd,
    )) = handles
    else {
        return;
    };

    let pad = 16;
    let gap = 10;
    let full_w = (cw - pad * 2).max(200);
    let half_w = (full_w - gap) / 2;
    let right_x = pad + half_w + gap;
    let right_w = full_w - half_w - gap;

    let refresh_w = 74;
    let search_w = (full_w - refresh_w - 8).max(120);

    let list_top = 302;
    let switch_h = 28;
    let switch_y = (ch - pad - switch_h).max(list_top + 60);
    let list_h = (switch_y - 8 - list_top).max(52);
    let coffee_w = 148;
    let switch_w = (full_w - coffee_w - gap).max(160);

    unsafe {
        let _ = MoveWindow(status_hwnd, pad, 14, full_w, 20, true);
        let _ = MoveWindow(result_hwnd, pad, 38, full_w, 20, true);
        let _ = MoveWindow(dedup_btn_hwnd, pad, 68, full_w, 32, true);
        let _ = MoveWindow(arrange_btn_hwnd, pad, 108, half_w, 30, true);
        let _ = MoveWindow(combine_btn_hwnd, right_x, 108, right_w, 30, true);
        let _ = MoveWindow(pause_btn_hwnd, pad, 146, half_w, 30, true);
        let _ = MoveWindow(exit_btn_hwnd, right_x, 146, right_w, 30, true);
        let _ = MoveWindow(startup_chk_hwnd, pad, 184, full_w, 24, true);
        let _ = MoveWindow(compact_chk_hwnd, pad, 210, full_w, 24, true);
        let _ = MoveWindow(search_label_hwnd, pad, 244, full_w, 20, true);
        let _ = MoveWindow(search_edit_hwnd, pad, 268, search_w, 26, true);
        let _ = MoveWindow(refresh_btn_hwnd, pad + search_w + 8, 268, refresh_w, 26, true);
        let _ = MoveWindow(folder_list_hwnd, pad, list_top, full_w, list_h, true);
        let _ = MoveWindow(switch_btn_hwnd, pad, switch_y, switch_w, switch_h, true);
        let _ = MoveWindow(
            coffee_btn_hwnd,
            pad + switch_w + gap,
            switch_y,
            coffee_w,
            switch_h,
            true,
        );
    }
}

fn collapse_to_dock_bar() {
    let Some((main_hwnd, dock_hwnd, enabled)) = WINDOW_RUNTIME.with(|cell| {
        let borrow = cell.borrow();
        let rt = borrow.as_ref()?;
        Some((rt.main_hwnd, rt.dock_hwnd, rt.compact_bar_mode))
    }) else {
        return;
    };
    if !enabled {
        return;
    }
    capture_and_save_bounds(main_hwnd);
    position_dock_bar(dock_hwnd);
    unsafe {
        // Minimize (instead of hiding) so explorer-dedupe remains visible on the taskbar.
        let _ = ShowWindow(main_hwnd, SW_MINIMIZE);
        let _ = ShowWindow(dock_hwnd, SW_SHOWNOACTIVATE);
        let _ = InvalidateRect(dock_hwnd, None, true);
    }
}

fn expand_from_dock_bar() {
    let Some((main_hwnd, dock_hwnd, enabled, last_bounds)) = WINDOW_RUNTIME.with(|cell| {
        let borrow = cell.borrow();
        let rt = borrow.as_ref()?;
        Some((rt.main_hwnd, rt.dock_hwnd, rt.compact_bar_mode, rt.last_bounds))
    }) else {
        return;
    };
    unsafe {
        let _ = ShowWindow(dock_hwnd, SW_HIDE);
        if IsIconic(main_hwnd).as_bool() {
            let _ = ShowWindow(main_hwnd, SW_RESTORE);
        }
    }
    apply_main_window_bounds(main_hwnd, enabled, last_bounds);
    unsafe {
        let _ = ShowWindow(main_hwnd, SW_SHOW);
        let _ = SetForegroundWindow(main_hwnd);
    }
    refresh_open_folders();
}

fn set_control_text(hwnd: HWND, text: &str) {
    let wide = to_wide_null(text);
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(wide.as_ptr()));
    }
}

fn get_control_text(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let copied = unsafe { GetWindowTextW(hwnd, &mut buf) };
    if copied <= 0 {
        return String::new();
    }
    std::ffi::OsString::from_wide(&buf[..copied as usize])
        .to_string_lossy()
        .into_owned()
}

fn set_control_font(hwnd: HWND, font: HFONT) {
    if !font.is_invalid() {
        unsafe {
            SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
        }
    }
}

fn load_embedded_icon(cx: i32, cy: i32) -> HICON {
    let Ok(hinstance) = (unsafe { GetModuleHandleW(None) }) else {
        return HICON::default();
    };
    unsafe {
        LoadImageW(
            hinstance,
            PCWSTR(1usize as *const u16),
            IMAGE_ICON,
            cx.max(16),
            cy.max(16),
            LR_DEFAULTCOLOR,
        )
    }
    .map(|h| HICON(h.0))
    .unwrap_or_default()
}

fn create_ui_font() -> HFONT {
    let face = to_wide_null("Segoe UI");
    let mut lf_face = [0u16; 32];
    for (dst, &src) in lf_face.iter_mut().zip(face.iter()) {
        *dst = src;
    }
    unsafe {
        CreateFontW(
            -15,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            (DEFAULT_PITCH.0 | FF_SWISS.0) as u32,
            PCWSTR(face.as_ptr()),
        )
    }
}

fn repopulate_folder_list() {
    let Some((search_hwnd, list_hwnd, entries)) = WINDOW_RUNTIME.with(|cell| {
        let borrow = cell.borrow();
        let rt = borrow.as_ref()?;
        Some((rt.search_edit_hwnd, rt.folder_list_hwnd, rt.entries.clone()))
    }) else {
        return;
    };

    let query = get_control_text(search_hwnd);
    let indices = filter_entry_indices(&entries, &query);

    let mut labels = Vec::with_capacity(indices.len());
    let mut targets = Vec::with_capacity(indices.len());
    for idx in indices {
        if let Some(entry) = entries.get(idx) {
            labels.push(format_entry_label(entry));
            targets.push((entry.hwnd, entry.tab_hwnd, entry.title.clone()));
        }
    }

    WINDOW_RUNTIME.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.filtered_targets = targets;
        }
    });

    // Perform all Win32 listbox updates *outside* any RefCell borrow so synchronous
    // Win32 notifications can never re-enter and panic.
    unsafe {
        SendMessageW(list_hwnd, LB_RESETCONTENT, WPARAM(0), LPARAM(0));
    }
    for label in &labels {
        let wide = to_wide_null(label);
        unsafe {
            SendMessageW(
                list_hwnd,
                LB_ADDSTRING,
                WPARAM(0),
                LPARAM(wide.as_ptr() as isize),
            );
        }
    }
    if !labels.is_empty() {
        unsafe {
            SendMessageW(list_hwnd, LB_SETCURSEL, WPARAM(0), LPARAM(0));
        }
    }
}

fn refresh_open_folders() {
    let entries = enumerate_explorer_windows().unwrap_or_default();
    WINDOW_RUNTIME.with(|cell| {
        if let Some(rt) = cell.borrow_mut().as_mut() {
            rt.entries = entries;
            rt.needs_refresh = false;
        }
    });
    repopulate_folder_list();
}

fn activate_selected_folder() {
    let Some((list_hwnd, filtered)) = WINDOW_RUNTIME.with(|cell| {
        let borrow = cell.borrow();
        let rt = borrow.as_ref()?;
        Some((rt.folder_list_hwnd, rt.filtered_targets.clone()))
    }) else {
        return;
    };

    let sel = unsafe { SendMessageW(list_hwnd, LB_GETCURSEL, WPARAM(0), LPARAM(0)).0 };
    let idx = if sel >= 0 { sel as usize } else { 0 };
    if let Some((target_hwnd, target_tab_hwnd, title)) = filtered.get(idx) {
        activate_window_and_tab(*target_hwnd, *target_tab_hwnd, title);
    }
}

fn set_result_text(text: &str) {
    let result_hwnd = WINDOW_RUNTIME.with(|cell| cell.borrow().as_ref().map(|rt| rt.result_hwnd));
    if let Some(h) = result_hwnd {
        set_control_text(h, text);
    }
}

unsafe extern "system" fn dock_bar_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_MOUSEMOVE => {
            let mut tme = TRACKMOUSEEVENT {
                cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_HOVER,
                hwndTrack: hwnd,
                dwHoverTime: 220,
            };
            let _ = TrackMouseEvent(&mut tme);
            LRESULT(0)
        }
        WM_MOUSEHOVER | WM_LBUTTONUP => {
            expand_from_dock_bar();
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            if !hdc.is_invalid() {
                let rc = RECT {
                    left: 0,
                    top: 0,
                    right: DOCK_W,
                    bottom: DOCK_H,
                };
                let _ = FillRect(hdc, &rc, GetSysColorBrush(COLOR_BTNFACE));

                let (icon_small, font, paused) = WINDOW_RUNTIME.with(|cell| {
                    cell.borrow()
                        .as_ref()
                        .map(|rt| (rt.icon_small, rt.font, rt.paused))
                        .unwrap_or((HICON::default(), HFONT::default(), false))
                });

                if !icon_small.0.is_null() {
                    let _ = DrawIconEx(hdc, 8, 7, icon_small, 16, 16, 0, None, DI_NORMAL);
                }

                let old_font = if !font.is_invalid() {
                    Some(SelectObject(hdc, HGDIOBJ(font.0)))
                } else {
                    None
                };

                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, COLORREF(GetSysColor(COLOR_WINDOWTEXT)));

                let label = if paused {
                    "explorer-dedupe (Paused) ▲"
                } else {
                    "explorer-dedupe  ▲"
                };
                let mut text_wide = to_wide_null(label);
                let mut text_rc = RECT {
                    left: 30,
                    top: 0,
                    right: DOCK_W - 6,
                    bottom: DOCK_H,
                };
                let _ = DrawTextW(
                    hdc,
                    &mut text_wide[..label.encode_utf16().count()],
                    &mut text_rc,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE,
                );

                if let Some(prev) = old_font {
                    let _ = SelectObject(hdc, prev);
                }
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_GETMINMAXINFO => {
            let mmi = lparam.0 as *mut MINMAXINFO;
            if !mmi.is_null() {
                (*mmi).ptMinTrackSize.x = MIN_MAIN_W;
                (*mmi).ptMinTrackSize.y = MIN_MAIN_H;
            }
            LRESULT(0)
        }
        WM_SIZE => {
            layout_child_controls(hwnd);
            LRESULT(0)
        }
        WM_EXITSIZEMOVE => {
            capture_and_save_bounds(hwnd);
            LRESULT(0)
        }
        WM_SYSCOMMAND => {
            if (wparam.0 & 0xFFF0) == SC_MINIMIZE as usize {
                let compact = WINDOW_RUNTIME.with(|cell| {
                    cell.borrow()
                        .as_ref()
                        .map(|rt| rt.compact_bar_mode)
                        .unwrap_or(false)
                });
                if compact {
                    collapse_to_dock_bar();
                    return LRESULT(0);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_ACTIVATE => {
            let active = (wparam.0 & 0xFFFF) != 0;
            if active {
                let dock_hwnd = WINDOW_RUNTIME.with(|cell| {
                    let mut borrow = cell.borrow_mut();
                    let rt = borrow.as_mut()?;
                    rt.needs_refresh = true;
                    Some(rt.dock_hwnd)
                });
                // Hide the compact bar whenever the main window is restored (e.g. via taskbar).
                if let Some(dh) = dock_hwnd {
                    let _ = ShowWindow(dh, SW_HIDE);
                }
            } else {
                let should_collapse = WINDOW_RUNTIME.with(|cell| {
                    cell.borrow()
                        .as_ref()
                        .map(|rt| rt.compact_bar_mode && !rt.busy_action)
                        .unwrap_or(false)
                });
                if should_collapse {
                    collapse_to_dock_bar();
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if wparam.0 == TIMER_ID {
                let (paused, needs_refresh) = WINDOW_RUNTIME.with(|cell| {
                    cell.borrow()
                        .as_ref()
                        .map(|rt| (rt.paused, rt.needs_refresh))
                        .unwrap_or((true, false))
                });
                if needs_refresh {
                    refresh_open_folders();
                }
                if !paused {
                    let closed = WatchSession::process_pending();
                    if let Some(last_msg) = closed.last() {
                        set_result_text(last_msg);
                        refresh_open_folders();
                    }
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = (wparam.0 & 0xFFFF) as isize;
            let notify = ((wparam.0 >> 16) & 0xFFFF) as u32;

            if cmd == IDC_SEARCH_EDIT && notify == EN_CHANGE {
                repopulate_folder_list();
                return LRESULT(0);
            }

            if cmd == IDC_FOLDER_LIST && notify == LBN_DBLCLK {
                activate_selected_folder();
                return LRESULT(0);
            }

            match cmd {
                IDC_DEDUP_NOW => {
                    WINDOW_RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow_mut().as_mut() {
                            rt.busy_action = true;
                        }
                    });
                    let msg_text = match dedup_all_now(false) {
                        Ok(summary) => {
                            if summary.closed == 0 && summary.skipped_multi_tab == 0 {
                                "No duplicate File Explorer windows or tabs found.".to_string()
                            } else if summary.skipped_multi_tab > 0 {
                                format!(
                                    "Closed {} duplicate(s); skipped {} multi-tab item(s).",
                                    summary.closed, summary.skipped_multi_tab
                                )
                            } else {
                                format!("Closed {} duplicate window(s)/tab(s).", summary.closed)
                            }
                        }
                        Err(e) => format!("Error checking windows: {e}"),
                    };
                    WatchSession::resync_known_windows();
                    WINDOW_RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow_mut().as_mut() {
                            rt.busy_action = false;
                        }
                    });
                    set_result_text(&msg_text);
                    refresh_open_folders();
                }
                IDC_ARRANGE => {
                    WINDOW_RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow_mut().as_mut() {
                            rt.busy_action = true;
                        }
                    });
                    let msg_text = match arrange_windows_side_by_side(hwnd.0 as isize) {
                        Ok(0) => "No File Explorer windows open to arrange.".to_string(),
                        Ok(1) => "Centered 1 File Explorer window.".to_string(),
                        Ok(n) => format!("Arranged {n} File Explorer windows side by side."),
                        Err(e) => format!("Could not arrange windows: {e}"),
                    };
                    WINDOW_RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow_mut().as_mut() {
                            rt.busy_action = false;
                        }
                    });
                    set_result_text(&msg_text);
                    refresh_open_folders();
                }
                IDC_COMBINE_TABS => {
                    let prev_paused = WINDOW_RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow_mut().as_mut() {
                            let old = rt.paused;
                            rt.paused = true;
                            rt.busy_action = true;
                            old
                        } else {
                            false
                        }
                    });
                    set_result_text("Combining windows into tabs...");

                    let msg_text = match combine_windows_into_tabs() {
                        Ok(s) => {
                            if s.combined == 0
                                && s.deduplicated == 0
                                && s.skipped_multi_tab == 0
                                && s.skipped_failed == 0
                            {
                                "Need at least 2 Explorer windows to combine into tabs.".to_string()
                            } else {
                                let mut parts = Vec::new();
                                if s.combined > 0 {
                                    parts.push(format!("combined {} tab(s)", s.combined));
                                }
                                if s.deduplicated > 0 {
                                    parts.push(format!("closed {} duplicate(s)", s.deduplicated));
                                }
                                if s.skipped_multi_tab > 0 {
                                    parts.push(format!("skipped {} multi-tab", s.skipped_multi_tab));
                                }
                                if s.skipped_failed > 0 {
                                    parts.push(format!("{} not verified", s.skipped_failed));
                                }
                                let joined = parts.join(", ");
                                format!("Tabs: {joined}.")
                            }
                        }
                        Err(e) => format!("Could not combine tabs: {e}"),
                    };

                    WatchSession::resync_known_windows();
                    WINDOW_RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow_mut().as_mut() {
                            rt.paused = prev_paused;
                            rt.busy_action = false;
                        }
                    });
                    set_result_text(&msg_text);
                    refresh_open_folders();
                }
                IDC_TOGGLE_PAUSE => {
                    let ui_update = WINDOW_RUNTIME.with(|cell| {
                        let mut borrow = cell.borrow_mut();
                        let rt = borrow.as_mut()?;
                        rt.paused = !rt.paused;
                        Some((rt.paused, rt.status_hwnd, rt.pause_btn_hwnd, rt.dock_hwnd))
                    });
                    if let Some((is_paused, status_hwnd, pause_btn_hwnd, dock_hwnd)) = ui_update {
                        if is_paused {
                            set_control_text(
                                status_hwnd,
                                "Status: Paused (not watching new windows)",
                            );
                            set_control_text(pause_btn_hwnd, "Resume Watching");
                            set_control_text(hwnd, &app_title(true));
                        } else {
                            WatchSession::resync_known_windows();
                            set_control_text(
                                status_hwnd,
                                "Status: Active — Watching for duplicate windows",
                            );
                            set_control_text(pause_btn_hwnd, "Pause Watching");
                            set_control_text(hwnd, &app_title(false));
                        }
                        let _ = InvalidateRect(dock_hwnd, None, true);
                    }
                }
                IDC_STARTUP_CHECK => {
                    let startup_chk_hwnd = WINDOW_RUNTIME.with(|cell| {
                        cell.borrow().as_ref().map(|rt| rt.startup_chk_hwnd)
                    });
                    if let Some(chk_hwnd) = startup_chk_hwnd {
                        let checked =
                            SendMessageW(chk_hwnd, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1;
                        match startup::set_startup_enabled(checked) {
                            Ok(()) => {
                                let note = if checked {
                                    "Enabled: starts minimized on Windows sign-in."
                                } else {
                                    "Disabled: removed from Windows startup."
                                };
                                set_result_text(note);
                            }
                            Err(e) => {
                                set_result_text(&format!("Could not update startup: {e}"));
                                let actual = if startup::is_startup_enabled() { 1 } else { 0 };
                                SendMessageW(chk_hwnd, BM_SETCHECK, WPARAM(actual), LPARAM(0));
                            }
                        }
                    }
                }
                IDC_COMPACT_BAR_CHECK => {
                    let handles = WINDOW_RUNTIME.with(|cell| {
                        cell.borrow()
                            .as_ref()
                            .map(|rt| (rt.compact_chk_hwnd, rt.dock_hwnd, rt.last_bounds))
                    });
                    if let Some((chk_hwnd, dock_hwnd, last_bounds)) = handles {
                        let checked =
                            SendMessageW(chk_hwnd, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1;
                        WINDOW_RUNTIME.with(|cell| {
                            if let Some(rt) = cell.borrow_mut().as_mut() {
                                rt.compact_bar_mode = checked;
                            }
                        });
                        let _ = startup::set_compact_bar_enabled(checked);
                        if checked {
                            apply_main_window_bounds(hwnd, true, last_bounds);
                            set_result_text(
                                "Compact bar ON: docks bottom-left, reopens at your last position.",
                            );
                        } else {
                            let _ = ShowWindow(dock_hwnd, SW_HIDE);
                            let _ = SetWindowPos(
                                hwnd,
                                HWND_NOTOPMOST,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE | SWP_NOSIZE,
                            );
                            set_result_text("Compact bar OFF: normal taskbar window mode.");
                        }
                    }
                }
                IDC_REFRESH_LIST => {
                    refresh_open_folders();
                }
                IDC_SWITCH_TO => {
                    activate_selected_folder();
                }
                IDC_COFFEE => {
                    WINDOW_RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow_mut().as_mut() {
                            rt.busy_action = true;
                        }
                    });
                    let title = to_wide_null("Support explorer-dedupe");
                    let body = to_wide_null(
                        "If you find explorer-dedupe valuable, please consider a small donation to encourage me to develop and share more free tools and resources like this.\n\nClick OK to open buymeacoffee.com/pbeens in your browser.",
                    );
                    let choice = MessageBoxW(
                        hwnd,
                        PCWSTR(body.as_ptr()),
                        PCWSTR(title.as_ptr()),
                        MB_OKCANCEL | MB_ICONINFORMATION,
                    );
                    WINDOW_RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow_mut().as_mut() {
                            rt.busy_action = false;
                        }
                    });
                    if choice == IDOK {
                        let verb = to_wide_null("open");
                        let url = to_wide_null(COFFEE_URL);
                        ShellExecuteW(
                            hwnd,
                            PCWSTR(verb.as_ptr()),
                            PCWSTR(url.as_ptr()),
                            PCWSTR::null(),
                            PCWSTR::null(),
                            SW_SHOW,
                        );
                    }
                }
                IDC_EXIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            capture_and_save_bounds(hwnd);
            let _ = KillTimer(hwnd, TIMER_ID);
            let runtime = WINDOW_RUNTIME.with(|cell| cell.borrow_mut().take());
            if let Some(rt) = runtime {
                if !rt.dock_hwnd.0.is_null() {
                    let _ = DestroyWindow(rt.dock_hwnd);
                }
                if !rt.font.is_invalid() {
                    let _ = DeleteObject(HGDIOBJ(rt.font.0));
                }
                if !rt.icon_big.0.is_null() {
                    let _ = DestroyIcon(rt.icon_big);
                }
                if !rt.icon_small.0.is_null() {
                    let _ = DestroyIcon(rt.icon_small);
                }
                drop(rt.session);
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Runs `explorer-dedupe` as a lightweight Windows 11 taskbar application.
pub fn run_taskbar_window(start_minimized: bool) -> windows::core::Result<()> {
    let Some(_instance_guard) = SingleInstanceGuard::acquire()? else {
        let class_name = to_wide_null(WINDOW_CLASS);
        if let Ok(existing) = unsafe { FindWindowW(PCWSTR(class_name.as_ptr()), PCWSTR::null()) } {
            if !existing.0.is_null() {
                unsafe {
                    if IsIconic(existing).as_bool() {
                        let _ = ShowWindow(existing, SW_RESTORE);
                    } else {
                        let _ = ShowWindow(existing, SW_SHOW);
                    }
                    let _ = SetForegroundWindow(existing);
                }
            }
        }
        return Ok(());
    };

    let hinstance = unsafe { GetModuleHandleW(None)? };
    let class_name = to_wide_null(WINDOW_CLASS);
    let dock_class_name = to_wide_null(DOCK_BAR_CLASS);
    let window_title = to_wide_null(&app_title(false));

    let icon_big = load_embedded_icon(
        unsafe { GetSystemMetrics(SM_CXICON) },
        unsafe { GetSystemMetrics(SM_CYICON) },
    );
    let icon_small = load_embedded_icon(
        unsafe { GetSystemMetrics(SM_CXSMICON) },
        unsafe { GetSystemMetrics(SM_CYSMICON) },
    );

    let wc = WNDCLASSW {
        lpfnWndProc: Some(main_wnd_proc),
        hInstance: hinstance.into(),
        hIcon: icon_big,
        hbrBackground: unsafe { GetSysColorBrush(COLOR_BTNFACE) },
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let dock_wc = WNDCLASSW {
        lpfnWndProc: Some(dock_bar_wnd_proc),
        hInstance: hinstance.into(),
        hCursor: unsafe { LoadCursorW(None, IDC_HAND).unwrap_or_default() },
        hbrBackground: unsafe { GetSysColorBrush(COLOR_BTNFACE) },
        lpszClassName: PCWSTR(dock_class_name.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&dock_wc);
    }

    let compact_enabled = startup::is_compact_bar_enabled();
    let saved_bounds = startup::load_window_bounds().filter(|&b| is_bounds_on_screen(b));

    let (init_x, init_y, init_w, init_h) = if let Some(b) = saved_bounds {
        (b.x, b.y, b.width.max(MIN_MAIN_W), b.height.max(MIN_MAIN_H))
    } else if compact_enabled {
        let b = default_dock_expanded_bounds();
        (b.x, b.y, b.width, b.height)
    } else {
        (CW_USEDEFAULT, CW_USEDEFAULT, MAIN_W, MAIN_H)
    };

    let main_ex = if compact_enabled {
        WS_EX_TOPMOST
    } else {
        WINDOW_EX_STYLE::default()
    };

    let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX | WS_THICKFRAME;
    let hwnd = unsafe {
        CreateWindowExW(
            main_ex,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_title.as_ptr()),
            style,
            init_x,
            init_y,
            init_w,
            init_h,
            None,
            None,
            hinstance,
            None,
        )?
    };

    let dock_title = to_wide_null("explorer-dedupe");
    let dock_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            PCWSTR(dock_class_name.as_ptr()),
            PCWSTR(dock_title.as_ptr()),
            WS_POPUP | WS_BORDER,
            0,
            0,
            DOCK_W,
            DOCK_H,
            None,
            None,
            hinstance,
            None,
        )?
    };

    unsafe {
        if !icon_big.0.is_null() {
            SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_BIG as usize),
                LPARAM(icon_big.0 as isize),
            );
        }
        if !icon_small.0.is_null() {
            SendMessageW(
                hwnd,
                WM_SETICON,
                WPARAM(ICON_SMALL as usize),
                LPARAM(icon_small.0 as isize),
            );
        }
    }

    let font = create_ui_font();
    let static_cls = to_wide_null("STATIC");
    let button_cls = to_wide_null("BUTTON");
    let edit_cls = to_wide_null("EDIT");
    let listbox_cls = to_wide_null("LISTBOX");

    let status_text = to_wide_null("Status: Active — Watching for duplicate windows");
    let status_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(static_cls.as_ptr()),
            PCWSTR(status_text.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            16,
            14,
            420,
            20,
            hwnd,
            HMENU(IDC_STATUS as *mut _),
            hinstance,
            None,
        )?
    };

    let result_text = to_wide_null("Minimize this window to keep it running on the taskbar.");
    let result_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(static_cls.as_ptr()),
            PCWSTR(result_text.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            16,
            38,
            420,
            20,
            hwnd,
            HMENU(IDC_RESULT as *mut _),
            hinstance,
            None,
        )?
    };

    let dedup_label = to_wide_null("Remove Duplicate Windows Now");
    let dedup_btn_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(dedup_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
            16,
            68,
            420,
            32,
            hwnd,
            HMENU(IDC_DEDUP_NOW as *mut _),
            hinstance,
            None,
        )?
    };

    let arrange_label = to_wide_null("Arrange Side by Side");
    let arrange_btn_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(arrange_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
            16,
            108,
            205,
            30,
            hwnd,
            HMENU(IDC_ARRANGE as *mut _),
            hinstance,
            None,
        )?
    };

    let combine_label = to_wide_null("Combine into Tabs");
    let combine_btn_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(combine_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
            231,
            108,
            205,
            30,
            hwnd,
            HMENU(IDC_COMBINE_TABS as *mut _),
            hinstance,
            None,
        )?
    };

    let pause_label = to_wide_null("Pause Watching");
    let pause_btn_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(pause_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
            16,
            146,
            205,
            30,
            hwnd,
            HMENU(IDC_TOGGLE_PAUSE as *mut _),
            hinstance,
            None,
        )?
    };

    let exit_label = to_wide_null("Exit");
    let exit_btn_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(exit_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
            231,
            146,
            205,
            30,
            hwnd,
            HMENU(IDC_EXIT as *mut _),
            hinstance,
            None,
        )?
    };

    let startup_label = to_wide_null("Start automatically with Windows (minimized)");
    let startup_chk_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(startup_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            16,
            184,
            420,
            24,
            hwnd,
            HMENU(IDC_STARTUP_CHECK as *mut _),
            hinstance,
            None,
        )?
    };

    let compact_label = to_wide_null("Always-on-top compact bar (bottom-left; hover or click)");
    let compact_chk_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(compact_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            16,
            210,
            420,
            24,
            hwnd,
            HMENU(IDC_COMPACT_BAR_CHECK as *mut _),
            hinstance,
            None,
        )?
    };

    let search_label_txt = to_wide_null("Search Open Folders (double-click or Enter to switch):");
    let search_label_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(static_cls.as_ptr()),
            PCWSTR(search_label_txt.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            16,
            244,
            420,
            20,
            hwnd,
            HMENU(IDC_SEARCH_LABEL as *mut _),
            hinstance,
            None,
        )?
    };

    let empty = to_wide_null("");
    let search_edit_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_CLIENTEDGE,
            PCWSTR(edit_cls.as_ptr()),
            PCWSTR(empty.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            16,
            268,
            338,
            26,
            hwnd,
            HMENU(IDC_SEARCH_EDIT as *mut _),
            hinstance,
            None,
        )?
    };

    let cue = to_wide_null("Filter by folder name or path...");
    unsafe {
        SendMessageW(
            search_edit_hwnd,
            EM_SETCUEBANNER,
            WPARAM(1),
            LPARAM(cue.as_ptr() as isize),
        );
    }

    let refresh_label = to_wide_null("Refresh");
    let refresh_btn_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(refresh_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
            362,
            268,
            74,
            26,
            hwnd,
            HMENU(IDC_REFRESH_LIST as *mut _),
            hinstance,
            None,
        )?
    };

    let folder_list_hwnd = unsafe {
        CreateWindowExW(
            WS_EX_CLIENTEDGE,
            PCWSTR(listbox_cls.as_ptr()),
            PCWSTR(empty.as_ptr()),
            WS_CHILD
                | WS_VISIBLE
                | WS_TABSTOP
                | WS_BORDER
                | WS_VSCROLL
                | WINDOW_STYLE((LBS_NOTIFY | LBS_NOINTEGRALHEIGHT) as u32),
            16,
            302,
            420,
            96,
            hwnd,
            HMENU(IDC_FOLDER_LIST as *mut _),
            hinstance,
            None,
        )?
    };

    let switch_label = to_wide_null("Switch To Selected Folder");
    let switch_btn_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(switch_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
            16,
            406,
            262,
            28,
            hwnd,
            HMENU(IDC_SWITCH_TO as *mut _),
            hinstance,
            None,
        )?
    };

    let coffee_label = to_wide_null("☕ Buy Me a Coffee");
    let coffee_btn_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(coffee_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(BS_PUSHBUTTON as u32),
            288,
            406,
            148,
            28,
            hwnd,
            HMENU(IDC_COFFEE as *mut _),
            hinstance,
            None,
        )?
    };

    for ctrl in [
        status_hwnd,
        result_hwnd,
        dedup_btn_hwnd,
        arrange_btn_hwnd,
        combine_btn_hwnd,
        pause_btn_hwnd,
        exit_btn_hwnd,
        startup_chk_hwnd,
        compact_chk_hwnd,
        search_label_hwnd,
        search_edit_hwnd,
        refresh_btn_hwnd,
        folder_list_hwnd,
        switch_btn_hwnd,
        coffee_btn_hwnd,
    ] {
        set_control_font(ctrl, font);
    }

    if startup::is_startup_enabled() {
        unsafe {
            SendMessageW(startup_chk_hwnd, BM_SETCHECK, WPARAM(1), LPARAM(0));
        }
    }
    if compact_enabled {
        unsafe {
            SendMessageW(compact_chk_hwnd, BM_SETCHECK, WPARAM(1), LPARAM(0));
        }
    }

    let session = WatchSession::start()?;

    WINDOW_RUNTIME.with(|cell| {
        *cell.borrow_mut() = Some(WindowRuntime {
            main_hwnd: hwnd,
            dock_hwnd,
            status_hwnd,
            result_hwnd,
            dedup_btn_hwnd,
            arrange_btn_hwnd,
            combine_btn_hwnd,
            pause_btn_hwnd,
            exit_btn_hwnd,
            startup_chk_hwnd,
            compact_chk_hwnd,
            search_label_hwnd,
            search_edit_hwnd,
            refresh_btn_hwnd,
            folder_list_hwnd,
            switch_btn_hwnd,
            coffee_btn_hwnd,
            font,
            icon_big,
            icon_small,
            paused: false,
            compact_bar_mode: compact_enabled,
            busy_action: false,
            needs_refresh: false,
            last_bounds: saved_bounds,
            entries: Vec::new(),
            filtered_targets: Vec::new(),
            session,
        });
    });

    layout_child_controls(hwnd);
    refresh_open_folders();

    if compact_enabled && start_minimized {
        collapse_to_dock_bar();
    } else {
        unsafe {
            let _ = ShowWindow(hwnd, if start_minimized { SW_MINIMIZE } else { SW_SHOW });
        }
    }

    unsafe {
        SetTimer(hwnd, TIMER_ID, 60, None);
    }

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() } {
        // Pressing Enter in the search box or folder list switches immediately to the selected window.
        if msg.message == WM_KEYDOWN && msg.wParam.0 == VK_RETURN.0 as usize {
            let focused = unsafe { GetFocus() };
            if focused == search_edit_hwnd || focused == folder_list_hwnd {
                activate_selected_folder();
                continue;
            }
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    Ok(())
}
