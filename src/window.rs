use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, DeleteObject, GetSysColorBrush, HFONT, HGDIOBJ, CLEARTYPE_QUALITY, COLOR_BTNFACE,
    DEFAULT_CHARSET, DEFAULT_PITCH, FF_SWISS, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyWindow, DispatchMessageW, FindWindowW,
    GetMessageW, GetSystemMetrics, IsIconic, KillTimer, LoadImageW, PostQuitMessage,
    RegisterClassW, SendMessageW, SetForegroundWindow, SetTimer, SetWindowTextW, ShowWindow,
    TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX, BS_PUSHBUTTON, CW_USEDEFAULT,
    HICON, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, MSG, SM_CXICON, SM_CXSMICON,
    SM_CYICON, SM_CYSMICON, SW_MINIMIZE, SW_RESTORE, SW_SHOW, WINDOW_EX_STYLE, WM_COMMAND,
    WM_DESTROY, WM_SETFONT, WM_SETICON, WM_TIMER, WNDCLASSW, WS_CAPTION, WS_CHILD, WS_MINIMIZEBOX,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE,
};

use crate::explorer::{dedup_all_now, WatchSession};
use crate::startup;
use crate::tray::SingleInstanceGuard;

const WINDOW_CLASS: &str = "ExplorerDedupeMainWindow";
const TIMER_ID: usize = 1;

const IDC_STATUS: isize = 2000;
const IDC_RESULT: isize = 2001;
const IDC_DEDUP_NOW: isize = 2002;
const IDC_TOGGLE_PAUSE: isize = 2003;
const IDC_STARTUP_CHECK: isize = 2004;
const IDC_EXIT: isize = 2005;

struct WindowRuntime {
    status_hwnd: HWND,
    result_hwnd: HWND,
    pause_btn_hwnd: HWND,
    startup_chk_hwnd: HWND,
    font: HFONT,
    icon_big: HICON,
    icon_small: HICON,
    paused: bool,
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

fn set_control_text(hwnd: HWND, text: &str) {
    let wide = to_wide_null(text);
    unsafe {
        let _ = SetWindowTextW(hwnd, PCWSTR(wide.as_ptr()));
    }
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

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER => {
            if wparam.0 == TIMER_ID {
                let paused = WINDOW_RUNTIME.with(|cell| {
                    cell.borrow().as_ref().map(|rt| rt.paused).unwrap_or(true)
                });
                if !paused {
                    WatchSession::process_pending();
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = (wparam.0 & 0xFFFF) as isize;
            match cmd {
                IDC_DEDUP_NOW => {
                    let msg_text = match dedup_all_now(false) {
                        Ok(summary) => {
                            if summary.closed == 0 && summary.skipped_multi_tab == 0 {
                                "No duplicate File Explorer windows found.".to_string()
                            } else if summary.skipped_multi_tab > 0 {
                                format!(
                                    "Closed {} duplicate(s); skipped {} multi-tab window(s).",
                                    summary.closed, summary.skipped_multi_tab
                                )
                            } else {
                                format!("Closed {} duplicate File Explorer window(s).", summary.closed)
                            }
                        }
                        Err(e) => format!("Error checking windows: {e}"),
                    };
                    WatchSession::resync_known_windows();
                    WINDOW_RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow().as_ref() {
                            set_control_text(rt.result_hwnd, &msg_text);
                        }
                    });
                }
                IDC_TOGGLE_PAUSE => {
                    WINDOW_RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow_mut().as_mut() {
                            rt.paused = !rt.paused;
                            if rt.paused {
                                set_control_text(
                                    rt.status_hwnd,
                                    "Status: Paused (not watching new windows)",
                                );
                                set_control_text(rt.pause_btn_hwnd, "Resume Watching");
                                set_control_text(hwnd, "explorer-dedupe (Paused)");
                            } else {
                                WatchSession::resync_known_windows();
                                set_control_text(
                                    rt.status_hwnd,
                                    "Status: Active — Watching for duplicate windows",
                                );
                                set_control_text(rt.pause_btn_hwnd, "Pause Watching");
                                set_control_text(hwnd, "explorer-dedupe");
                            }
                        }
                    });
                }
                IDC_STARTUP_CHECK => {
                    WINDOW_RUNTIME.with(|cell| {
                        if let Some(rt) = cell.borrow().as_ref() {
                            let checked = SendMessageW(
                                rt.startup_chk_hwnd,
                                BM_GETCHECK,
                                WPARAM(0),
                                LPARAM(0),
                            )
                            .0 == 1;
                            match startup::set_startup_enabled(checked) {
                                Ok(()) => {
                                    let note = if checked {
                                        "Enabled: starts minimized on Windows sign-in."
                                    } else {
                                        "Disabled: removed from Windows startup."
                                    };
                                    set_control_text(rt.result_hwnd, note);
                                }
                                Err(e) => {
                                    set_control_text(
                                        rt.result_hwnd,
                                        &format!("Could not update startup: {e}"),
                                    );
                                    // Revert checkbox to actual state
                                    let actual = if startup::is_startup_enabled() { 1 } else { 0 };
                                    SendMessageW(
                                        rt.startup_chk_hwnd,
                                        BM_SETCHECK,
                                        WPARAM(actual),
                                        LPARAM(0),
                                    );
                                }
                            }
                        }
                    });
                }
                IDC_EXIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, TIMER_ID);
            WINDOW_RUNTIME.with(|cell| {
                if let Some(rt) = cell.borrow_mut().take() {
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
            });
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

/// Runs `explorer-dedupe` as a lightweight Windows 11 taskbar application.
pub fn run_taskbar_window(start_minimized: bool) -> windows::core::Result<()> {
    let Some(_instance_guard) = SingleInstanceGuard::acquire()? else {
        // Bring the existing taskbar window to the foreground if already running.
        let class_name = to_wide_null(WINDOW_CLASS);
        if let Ok(existing) = unsafe { FindWindowW(PCWSTR(class_name.as_ptr()), PCWSTR::null()) } {
            if !existing.0.is_null() {
                unsafe {
                    if IsIconic(existing).as_bool() {
                        let _ = ShowWindow(existing, SW_RESTORE);
                    }
                    let _ = SetForegroundWindow(existing);
                }
            }
        }
        return Ok(());
    };

    let hinstance = unsafe { GetModuleHandleW(None)? };
    let class_name = to_wide_null(WINDOW_CLASS);
    let window_title = to_wide_null("explorer-dedupe");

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

    let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_title.as_ptr()),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            390,
            235,
            None,
            None,
            hinstance,
            None,
        )?
    };

    unsafe {
        if !icon_big.0.is_null() {
            SendMessageW(hwnd, WM_SETICON, WPARAM(ICON_BIG as usize), LPARAM(icon_big.0 as isize));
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

    let status_text = to_wide_null("Status: Active — Watching for duplicate windows");
    let status_hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(static_cls.as_ptr()),
            PCWSTR(status_text.as_ptr()),
            WS_CHILD | WS_VISIBLE,
            16,
            16,
            344,
            22,
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::HMENU(IDC_STATUS as *mut _),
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
            42,
            344,
            22,
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::HMENU(IDC_RESULT as *mut _),
            hinstance,
            None,
        )?
    };

    let dedup_label = to_wide_null("Remove Duplicate Windows Now");
    let dedup_btn = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(dedup_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32),
            16,
            76,
            342,
            32,
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::HMENU(IDC_DEDUP_NOW as *mut _),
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
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32),
            16,
            116,
            166,
            30,
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::HMENU(IDC_TOGGLE_PAUSE as *mut _),
            hinstance,
            None,
        )?
    };

    let exit_label = to_wide_null("Exit");
    let exit_btn = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(button_cls.as_ptr()),
            PCWSTR(exit_label.as_ptr()),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_PUSHBUTTON as u32),
            192,
            116,
            166,
            30,
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::HMENU(IDC_EXIT as *mut _),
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
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            16,
            158,
            342,
            24,
            hwnd,
            windows::Win32::UI::WindowsAndMessaging::HMENU(IDC_STARTUP_CHECK as *mut _),
            hinstance,
            None,
        )?
    };

    for ctrl in [
        status_hwnd,
        result_hwnd,
        dedup_btn,
        pause_btn_hwnd,
        exit_btn,
        startup_chk_hwnd,
    ] {
        set_control_font(ctrl, font);
    }

    if startup::is_startup_enabled() {
        unsafe {
            SendMessageW(startup_chk_hwnd, BM_SETCHECK, WPARAM(1), LPARAM(0));
        }
    }

    let session = WatchSession::start()?;

    WINDOW_RUNTIME.with(|cell| {
        *cell.borrow_mut() = Some(WindowRuntime {
            status_hwnd,
            result_hwnd,
            pause_btn_hwnd,
            startup_chk_hwnd,
            font,
            icon_big,
            icon_small,
            paused: false,
            session,
        });
    });

    unsafe {
        let _ = ShowWindow(hwnd, if start_minimized { SW_MINIMIZE } else { SW_SHOW });
        SetTimer(hwnd, TIMER_ID, 60, None);
    }

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() } {
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    Ok(())
}
