use std::cell::RefCell;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, LRESULT, POINT, WPARAM,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::{
    ExtractIconExW, Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_INFO,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
    DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics, KillTimer,
    LoadIconW, LoadImageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SetForegroundWindow, SetTimer, TrackPopupMenu, TranslateMessage, CW_USEDEFAULT, HICON,
    IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR, MF_CHECKED, MF_GRAYED, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, MSG, SM_CXSMICON, SM_CYSMICON, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RIGHTBUTTON,
    WINDOW_EX_STYLE, WM_APP, WM_COMMAND, WM_DESTROY, WM_LBUTTONUP, WM_RBUTTONUP, WM_TIMER,
    WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

use crate::explorer::{dedup_all_now, WatchSession};
use crate::startup;

const WM_TRAY_ICON: u32 = WM_APP + 1;
const TRAY_ICON_ID: u32 = 1;
const TIMER_ID: usize = 1;

const IDM_STATUS: usize = 1000;
const IDM_DEDUP_NOW: usize = 1001;
const IDM_TOGGLE_PAUSE: usize = 1002;
const IDM_TOGGLE_STARTUP: usize = 1003;
const IDM_EXIT: usize = 1004;

/// Named mutex guard ensuring only one background instance runs per user session.
pub struct SingleInstanceGuard(HANDLE);

impl SingleInstanceGuard {
    pub fn acquire() -> windows::core::Result<Option<Self>> {
        let name = to_wide_null("Local\\explorer-dedupe-single-instance");
        let handle = unsafe { CreateMutexW(None, false, PCWSTR(name.as_ptr()))? };
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(handle);
            }
            return Ok(None);
        }
        Ok(Some(Self(handle)))
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }
}

struct TrayRuntime {
    hwnd: HWND,
    icon: HICON,
    owns_icon: bool,
    taskbar_created_msg: u32,
    paused: bool,
    session: WatchSession,
}

thread_local! {
    static TRAY_RUNTIME: RefCell<Option<TrayRuntime>> = const { RefCell::new(None) };
}

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

fn copy_wide_into(dest: &mut [u16], text: &str) {
    dest.fill(0);
    let max_len = dest.len().saturating_sub(1);
    for (dst, src) in dest
        .iter_mut()
        .take(max_len)
        .zip(OsStr::new(text).encode_wide())
    {
        *dst = src;
    }
}

fn load_tray_icon() -> (HICON, bool) {
    // 1. Load our embedded multi-resolution application icon (resource ID 1) at native tray DPI.
    if let Ok(hinstance) = unsafe { GetModuleHandleW(None) } {
        let cx = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16);
        let cy = unsafe { GetSystemMetrics(SM_CYSMICON) }.max(16);
        if let Ok(handle) = unsafe {
            LoadImageW(
                hinstance,
                PCWSTR(1usize as *const u16),
                IMAGE_ICON,
                cx,
                cy,
                LR_DEFAULTCOLOR,
            )
        } {
            if !handle.0.is_null() {
                return (HICON(handle.0), true);
            }
        }
    }

    // 2. Fallback: standard Windows folder icon from shell32.dll (index 4).
    let shell32 = to_wide_null("shell32.dll");
    let mut small_icon = HICON::default();
    let count = unsafe {
        ExtractIconExW(
            PCWSTR(shell32.as_ptr()),
            4,
            None,
            Some(&mut small_icon),
            1,
        )
    };
    if count > 0 && !small_icon.0.is_null() {
        return (small_icon, true);
    }

    // 3. Final fallback: built-in application icon.
    let fallback = unsafe { LoadIconW(None, IDI_APPLICATION) }.unwrap_or_default();
    (fallback, false)
}

fn tooltip_text(paused: bool) -> &'static str {
    if paused {
        "explorer-dedupe (Paused)"
    } else {
        "explorer-dedupe (Active)"
    }
}

fn add_tray_icon(hwnd: HWND, icon: HICON, paused: bool) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_ICON,
        hIcon: icon,
        ..Default::default()
    };
    copy_wide_into(&mut nid.szTip, tooltip_text(paused));
    unsafe {
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

fn update_tray_tooltip(hwnd: HWND, paused: bool) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_TIP,
        ..Default::default()
    };
    copy_wide_into(&mut nid.szTip, tooltip_text(paused));
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn show_tray_balloon(hwnd: HWND, title: &str, body: &str) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_INFO,
        dwInfoFlags: NIIF_INFO,
        ..Default::default()
    };
    copy_wide_into(&mut nid.szInfoTitle, title);
    copy_wide_into(&mut nid.szInfo, body);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_MODIFY, &nid);
    }
}

fn remove_tray_icon(hwnd: HWND) {
    let nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        ..Default::default()
    };
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

fn show_context_menu(hwnd: HWND, paused: bool) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };

        let status_label = to_wide_null(if paused {
            "Status: Paused"
        } else {
            "Status: Active"
        });
        let _ = AppendMenuW(
            menu,
            MF_STRING | MF_GRAYED,
            IDM_STATUS,
            PCWSTR(status_label.as_ptr()),
        );
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

        let dedup_label = to_wide_null("Remove duplicate windows now");
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            IDM_DEDUP_NOW,
            PCWSTR(dedup_label.as_ptr()),
        );

        let pause_label = to_wide_null(if paused {
            "Resume automatic deduplication"
        } else {
            "Pause automatic deduplication"
        });
        let _ = AppendMenuW(
            menu,
            MF_STRING,
            IDM_TOGGLE_PAUSE,
            PCWSTR(pause_label.as_ptr()),
        );

        let startup_flags = if startup::is_startup_enabled() {
            MF_STRING | MF_CHECKED
        } else {
            MF_STRING | MF_UNCHECKED
        };
        let startup_label = to_wide_null("Start with Windows");
        let _ = AppendMenuW(
            menu,
            startup_flags,
            IDM_TOGGLE_STARTUP,
            PCWSTR(startup_label.as_ptr()),
        );

        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());

        let exit_label = to_wide_null("Exit");
        let _ = AppendMenuW(menu, MF_STRING, IDM_EXIT, PCWSTR(exit_label.as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RIGHTBUTTON,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    // Handle TaskbarCreated (when explorer.exe restarts) to restore our tray icon.
    let is_taskbar_created = TRAY_RUNTIME.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|rt| rt.taskbar_created_msg != 0 && msg == rt.taskbar_created_msg)
            .unwrap_or(false)
    });
    if is_taskbar_created {
        TRAY_RUNTIME.with(|cell| {
            if let Some(rt) = cell.borrow().as_ref() {
                add_tray_icon(rt.hwnd, rt.icon, rt.paused);
            }
        });
        return LRESULT(0);
    }

    match msg {
        WM_TIMER => {
            if wparam.0 == TIMER_ID {
                let paused = TRAY_RUNTIME.with(|cell| {
                    cell.borrow().as_ref().map(|rt| rt.paused).unwrap_or(true)
                });
                if !paused {
                    WatchSession::process_pending();
                }
            }
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            let event = lparam.0 as u32;
            if event == WM_RBUTTONUP || event == WM_LBUTTONUP {
                let paused = TRAY_RUNTIME.with(|cell| {
                    cell.borrow().as_ref().map(|rt| rt.paused).unwrap_or(false)
                });
                show_context_menu(hwnd, paused);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = wparam.0 & 0xFFFF;
            match cmd {
                IDM_DEDUP_NOW => {
                    if let Ok(summary) = dedup_all_now(false) {
                        let body = if summary.closed == 0 && summary.skipped_multi_tab == 0 {
                            "No duplicate File Explorer windows found.".to_string()
                        } else if summary.skipped_multi_tab > 0 {
                            format!(
                                "Closed {} duplicate window(s); skipped {} multi-tab window(s) for safety.",
                                summary.closed, summary.skipped_multi_tab
                            )
                        } else {
                            format!("Closed {} duplicate File Explorer window(s).", summary.closed)
                        };
                        show_tray_balloon(hwnd, "explorer-dedupe", &body);
                    }
                    WatchSession::resync_known_windows();
                }
                IDM_TOGGLE_PAUSE => {
                    let new_paused = TRAY_RUNTIME.with(|cell| {
                        let mut borrow = cell.borrow_mut();
                        if let Some(rt) = borrow.as_mut() {
                            rt.paused = !rt.paused;
                            rt.paused
                        } else {
                            false
                        }
                    });
                    if !new_paused {
                        // Resync so windows opened while paused aren't retroactively closed.
                        WatchSession::resync_known_windows();
                    }
                    update_tray_tooltip(hwnd, new_paused);
                }
                IDM_TOGGLE_STARTUP => {
                    let currently_enabled = startup::is_startup_enabled();
                    match startup::set_startup_enabled(!currently_enabled) {
                        Ok(()) => {
                            let body = if !currently_enabled {
                                "Will now start automatically when you sign in to Windows."
                            } else {
                                "Removed from Windows startup."
                            };
                            show_tray_balloon(hwnd, "explorer-dedupe", body);
                        }
                        Err(e) => {
                            show_tray_balloon(
                                hwnd,
                                "explorer-dedupe",
                                &format!("Could not update startup setting: {e}"),
                            );
                        }
                    }
                }
                IDM_EXIT => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, TIMER_ID);
            remove_tray_icon(hwnd);
            TRAY_RUNTIME.with(|cell| {
                if let Some(rt) = cell.borrow_mut().take() {
                    if rt.owns_icon && !rt.icon.0.is_null() {
                        let _ = DestroyIcon(rt.icon);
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

/// Runs `explorer-dedupe` silently in the Windows 11 system tray.
pub fn run_tray_loop() -> windows::core::Result<()> {
    let Some(_instance_guard) = SingleInstanceGuard::acquire()? else {
        // Another instance is already running in this session.
        return Ok(());
    };

    let hinstance = unsafe { GetModuleHandleW(None)? };
    let class_name = to_wide_null("ExplorerDedupeTrayWindow");
    let window_title = to_wide_null("explorer-dedupe");

    let wc = WNDCLASSW {
        lpfnWndProc: Some(tray_wnd_proc),
        hInstance: hinstance.into(),
        lpszClassName: PCWSTR(class_name.as_ptr()),
        ..Default::default()
    };
    unsafe {
        RegisterClassW(&wc);
    }

    let hwnd = unsafe {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(window_title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            None,
            None,
            hinstance,
            None,
        )?
    };

    let session = WatchSession::start()?;
    let (icon, owns_icon) = load_tray_icon();
    let taskbar_msg_name = to_wide_null("TaskbarCreated");
    let taskbar_created_msg = unsafe { RegisterWindowMessageW(PCWSTR(taskbar_msg_name.as_ptr())) };

    TRAY_RUNTIME.with(|cell| {
        *cell.borrow_mut() = Some(TrayRuntime {
            hwnd,
            icon,
            owns_icon,
            taskbar_created_msg,
            paused: false,
            session,
        });
    });

    add_tray_icon(hwnd, icon, false);
    unsafe {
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
