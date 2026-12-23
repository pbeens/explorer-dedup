use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

use windows::core::{Interface, PWSTR, VARIANT};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IServiceProvider,
    CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Shell::{
    IFolderView, IShellBrowser, IShellItem, IShellWindows, IWebBrowser2, SID_STopLevelBrowser,
    ShellWindows, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, DispatchMessageW, GetClassNameW, GetForegroundWindow, GetMessageW,
    GetWindowThreadProcessId, IsIconic, KillTimer, PostMessageW, SetForegroundWindow, SetTimer,
    ShowWindow, TranslateMessage, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, EVENT_OBJECT_SHOW,
    EVENT_SYSTEM_FOREGROUND, MSG, OBJID_WINDOW, SW_RESTORE, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_CLOSE, WM_TIMER,
};

use crate::dedup::{
    count_tabs_per_hwnd, plan_dedup_all, plan_dedup_for_new_window, DedupSkip, ExplorerEntry,
};
use crate::normalize::{
    normalize_virtual_parsing_name, resolve_filesystem_identity, FolderIdentity,
};

/// RAII guard for STA COM initialization on the current thread.
pub struct ComGuard;

impl ComGuard {
    pub fn init_sta() -> windows::core::Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
        Ok(Self)
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

/// RAII guard for `AttachThreadInput` to guarantee immediate detach even on early return.
struct ThreadInputGuard {
    current_tid: u32,
    foreground_tid: u32,
    attached: bool,
}

impl ThreadInputGuard {
    fn attach(foreground_tid: u32) -> Self {
        let current_tid = unsafe { GetCurrentThreadId() };
        let attached = if foreground_tid != 0 && foreground_tid != current_tid {
            unsafe { AttachThreadInput(current_tid, foreground_tid, true).as_bool() }
        } else {
            false
        };
        Self {
            current_tid,
            foreground_tid,
            attached,
        }
    }
}

impl Drop for ThreadInputGuard {
    fn drop(&mut self) {
        if self.attached {
            unsafe {
                let _ = AttachThreadInput(self.current_tid, self.foreground_tid, false);
            }
        }
    }
}

/// RAII guard for `SetWinEventHook`.
struct WinEventHookGuard(HWINEVENTHOOK);

impl Drop for WinEventHookGuard {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = UnhookWinEvent(self.0);
            }
        }
    }
}

/// Helper to read and free a COM-allocated `PWSTR`.
unsafe fn take_pwstr(ptr: PWSTR) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    let s = ptr.to_string().ok();
    CoTaskMemFree(Some(ptr.0 as *const _));
    s
}

/// Returns true if `hwnd` is a top-level Windows File Explorer window (`CabinetWClass`).
pub fn is_cabinet_window(hwnd: HWND) -> bool {
    if hwnd.0.is_null() {
        return false;
    }
    let mut buf = [0u16; 64];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return false;
    }
    String::from_utf16_lossy(&buf[..len as usize]) == "CabinetWClass"
}

/// Enumerates all open File Explorer (`CabinetWClass`) entries via `IShellWindows`.
pub fn enumerate_explorer_windows() -> windows::core::Result<Vec<ExplorerEntry>> {
    let shell_windows: IShellWindows =
        unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)? };
    let count = unsafe { shell_windows.Count()? };
    let mut entries = Vec::with_capacity(count.max(0) as usize);

    for i in 0..count {
        let item_disp = match unsafe { shell_windows.Item(&VARIANT::from(i)) } {
            Ok(d) => d,
            Err(_) => continue,
        };

        let browser: IWebBrowser2 = match item_disp.cast() {
            Ok(b) => b,
            Err(_) => continue,
        };

        let raw_hwnd = match unsafe { browser.HWND() } {
            Ok(h) => h.0 as isize,
            Err(_) => continue,
        };

        let hwnd = HWND(raw_hwnd as *mut _);
        if !is_cabinet_window(hwnd) {
            continue;
        }

        let title = unsafe { browser.LocationName() }
            .ok()
            .map(|b| b.to_string())
            .unwrap_or_default();

        let (tab_hwnd, identity) = extract_tab_and_identity(&browser);

        entries.push(ExplorerEntry {
            hwnd: raw_hwnd,
            tab_hwnd,
            title,
            identity,
        });
    }

    Ok(entries)
}

fn extract_tab_and_identity(browser: &IWebBrowser2) -> (isize, FolderIdentity) {
    let sp: IServiceProvider = match browser.cast() {
        Ok(sp) => sp,
        Err(_) => return (0, FolderIdentity::Unknown),
    };

    let shell_browser: IShellBrowser = match unsafe { sp.QueryService(&SID_STopLevelBrowser) } {
        Ok(sb) => sb,
        Err(_) => return (0, FolderIdentity::Unknown),
    };

    let tab_hwnd = unsafe { shell_browser.GetWindow() }
        .map(|h| h.0 as isize)
        .unwrap_or(0);

    let shell_view = match unsafe { shell_browser.QueryActiveShellView() } {
        Ok(sv) => sv,
        Err(_) => return (tab_hwnd, FolderIdentity::Unknown),
    };

    let folder_view: IFolderView = match shell_view.cast() {
        Ok(fv) => fv,
        Err(_) => return (tab_hwnd, FolderIdentity::Unknown),
    };

    let shell_item: IShellItem = match unsafe { folder_view.GetFolder() } {
        Ok(item) => item,
        Err(_) => return (tab_hwnd, FolderIdentity::Unknown),
    };

    // 1. Prefer filesystem path for real folders (local, mapped drive, UNC, OneDrive).
    if let Ok(pwstr) = unsafe { shell_item.GetDisplayName(SIGDN_FILESYSPATH) } {
        if let Some(fs_path) = unsafe { take_pwstr(pwstr) } {
            let id = resolve_filesystem_identity(&fs_path);
            if id != FolderIdentity::Unknown {
                return (tab_hwnd, id);
            }
        }
    }

    // 2. Fall back to desktop-absolute parsing name for virtual folders (Recycle Bin, Home, This PC).
    if let Ok(pwstr) = unsafe { shell_item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING) } {
        if let Some(parsing_raw) = unsafe { take_pwstr(pwstr) } {
            if let Some(parsing_name) = normalize_virtual_parsing_name(&parsing_raw) {
                let display = unsafe { shell_item.GetDisplayName(SIGDN_NORMALDISPLAY) }
                    .ok()
                    .and_then(|p| unsafe { take_pwstr(p) })
                    .unwrap_or(parsing_raw);
                return (
                    tab_hwnd,
                    FolderIdentity::Virtual {
                        parsing_name,
                        display,
                    },
                );
            }
        }
    }

    (tab_hwnd, FolderIdentity::Unknown)
}

/// Restores `target_hwnd` if minimized and brings it reliably to the foreground.
pub fn activate_window(target_hwnd: isize) {
    let target = HWND(target_hwnd as *mut _);
    if target.0.is_null() {
        return;
    }

    let is_minimized = unsafe { IsIconic(target).as_bool() };
    let foreground = unsafe { GetForegroundWindow() };

    if foreground == target {
        if is_minimized {
            unsafe {
                let _ = ShowWindow(target, SW_RESTORE);
            }
        }
        return;
    }

    let fore_tid = if !foreground.0.is_null() {
        unsafe { GetWindowThreadProcessId(foreground, None) }
    } else {
        0
    };

    let _guard = ThreadInputGuard::attach(fore_tid);

    if is_minimized {
        unsafe {
            let _ = ShowWindow(target, SW_RESTORE);
        }
    }
    unsafe {
        let _ = BringWindowToTop(target);
        let _ = SetForegroundWindow(target);
    }
}

/// Re-verifies right before closing that `close_hwnd` still has exactly 1 tab
/// and still displays `expected_key`, then posts `WM_CLOSE`.
pub fn close_window_safely(close_hwnd: isize, expected_key: &str) -> bool {
    let Ok(snapshot) = enumerate_explorer_windows() else {
        return false;
    };

    let tab_counts = count_tabs_per_hwnd(&snapshot);
    if tab_counts.get(&close_hwnd).copied().unwrap_or(0) != 1 {
        return false;
    }

    let matches = snapshot.iter().any(|e| {
        e.hwnd == close_hwnd && e.identity.comparison_key().as_deref() == Some(expected_key)
    });

    if !matches {
        return false;
    }

    let target = HWND(close_hwnd as *mut _);
    unsafe { PostMessageW(target, WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() }
}

// --- Event-driven Watch Loop (STA thread-local state) ---

struct WatchState {
    known_hwnds: HashSet<isize>,
    pending_new: HashMap<isize, PendingWindow>,
}

struct PendingWindow {
    first_seen: Instant,
    attempts: u32,
}

thread_local! {
    static WATCH_STATE: RefCell<Option<WatchState>> = const { RefCell::new(None) };
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    _id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    if id_object != OBJID_WINDOW.0 || hwnd.0.is_null() {
        return;
    }

    let raw = hwnd.0 as isize;

    if event == EVENT_OBJECT_DESTROY {
        WATCH_STATE.with(|cell| {
            if let Some(state) = cell.borrow_mut().as_mut() {
                state.known_hwnds.remove(&raw);
                state.pending_new.remove(&raw);
            }
        });
        return;
    }

    if (event == EVENT_OBJECT_SHOW
        || event == EVENT_OBJECT_CREATE
        || event == EVENT_SYSTEM_FOREGROUND)
        && is_cabinet_window(hwnd)
    {
        WATCH_STATE.with(|cell| {
            if let Some(state) = cell.borrow_mut().as_mut() {
                if !state.known_hwnds.contains(&raw) && !state.pending_new.contains_key(&raw) {
                    state.pending_new.insert(
                        raw,
                        PendingWindow {
                            first_seen: Instant::now(),
                            attempts: 0,
                        },
                    );
                }
            }
        });
    }
}

/// Summary of a one-shot `dedup_all_now` pass.
#[derive(Debug, Default, Clone, Copy)]
pub struct DedupSummary {
    pub closed: usize,
    pub skipped_multi_tab: usize,
    pub skipped_reverify: usize,
}

/// Runs a one-shot deduplication pass over all currently open File Explorer windows.
pub fn dedup_all_now(dry_run: bool) -> windows::core::Result<DedupSummary> {
    let entries = enumerate_explorer_windows()?;
    let (actions, skips) = plan_dedup_all(&entries);
    let mut summary = DedupSummary::default();

    for action in &actions {
        if dry_run {
            println!(
                "[dry-run] Would keep HWND {} and close duplicate HWND {} ({})",
                action.keep_hwnd, action.close_hwnd, action.folder_display
            );
        } else {
            activate_window(action.keep_hwnd);
            if close_window_safely(action.close_hwnd, &action.comparison_key) {
                summary.closed += 1;
                println!(
                    "[dedup] Kept HWND {} and closed duplicate HWND {} ({})",
                    action.keep_hwnd, action.close_hwnd, action.folder_display
                );
            } else {
                summary.skipped_reverify += 1;
                println!(
                    "[safety] Skipped closing HWND {} after pre-close re-verification ({})",
                    action.close_hwnd, action.folder_display
                );
            }
        }
    }

    for skip in &skips {
        match skip {
            DedupSkip::MultiTabWindow {
                hwnd,
                tab_count,
                folder_display,
            } => {
                summary.skipped_multi_tab += 1;
                println!(
                    "[safety] Skipped duplicate HWND {} because it has {} tabs ({})",
                    hwnd, tab_count, folder_display
                );
            }
        }
    }

    Ok(summary)
}

/// Active WinEvent watch session; dropping it unhooks all WinEvent hooks and clears thread state.
pub struct WatchSession {
    _guard_create: WinEventHookGuard,
    _guard_show: WinEventHookGuard,
    _guard_foreground: WinEventHookGuard,
}

impl WatchSession {
    pub fn start() -> windows::core::Result<Self> {
        let initial = enumerate_explorer_windows()?;
        let known_hwnds: HashSet<isize> = initial.iter().map(|e| e.hwnd).collect();

        WATCH_STATE.with(|cell| {
            *cell.borrow_mut() = Some(WatchState {
                known_hwnds,
                pending_new: HashMap::new(),
            });
        });

        let hook_create = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_CREATE,
                EVENT_OBJECT_DESTROY,
                None,
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        let hook_show = unsafe {
            SetWinEventHook(
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_SHOW,
                None,
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        let hook_foreground = unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };

        Ok(Self {
            _guard_create: WinEventHookGuard(hook_create),
            _guard_show: WinEventHookGuard(hook_show),
            _guard_foreground: WinEventHookGuard(hook_foreground),
        })
    }

    pub fn known_count(&self) -> usize {
        WATCH_STATE.with(|cell| {
            cell.borrow()
                .as_ref()
                .map(|s| s.known_hwnds.len())
                .unwrap_or(0)
        })
    }

    /// Re-seeds `known_hwnds` with all currently open Explorer windows and clears pending checks.
    pub fn resync_known_windows() {
        if let Ok(entries) = enumerate_explorer_windows() {
            let known: HashSet<isize> = entries.iter().map(|e| e.hwnd).collect();
            WATCH_STATE.with(|cell| {
                if let Some(state) = cell.borrow_mut().as_mut() {
                    state.known_hwnds = known;
                    state.pending_new.clear();
                }
            });
        }
    }

    /// Processes any newly detected `CabinetWClass` windows queued by the WinEvent hooks.
    pub fn process_pending() {
        process_pending_windows();
    }
}

impl Drop for WatchSession {
    fn drop(&mut self) {
        WATCH_STATE.with(|cell| {
            *cell.borrow_mut() = None;
        });
    }
}

/// Runs the foreground terminal STA event loop (`--watch`).
pub fn run_watch_loop() -> windows::core::Result<()> {
    let session = WatchSession::start()?;

    println!(
        "Watching for duplicate File Explorer windows ({} existing window(s) tracked). Press Ctrl+C to stop.",
        session.known_count()
    );

    // Lightweight 60ms timer only inspects IShellWindows when `pending_new` is non-empty.
    let timer_id = unsafe { SetTimer(HWND::default(), 0, 60, None) };

    let mut msg = MSG::default();
    while unsafe { GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() } {
        if msg.message == WM_TIMER {
            WatchSession::process_pending();
        }
        unsafe {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    if timer_id != 0 {
        unsafe {
            let _ = KillTimer(HWND::default(), timer_id);
        }
    }

    Ok(())
}

fn process_pending_windows() {
    let has_pending = WATCH_STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|s| !s.pending_new.is_empty())
            .unwrap_or(false)
    });

    if !has_pending {
        return;
    }

    let Ok(snapshot) = enumerate_explorer_windows() else {
        return;
    };

    // Collect candidates to inspect outside the RefCell borrow.
    let candidates: Vec<(isize, u32, Duration)> = WATCH_STATE.with(|cell| {
        let mut borrow = cell.borrow_mut();
        let Some(state) = borrow.as_mut() else {
            return Vec::new();
        };
        state
            .pending_new
            .iter_mut()
            .map(|(&hwnd, p)| {
                p.attempts += 1;
                (hwnd, p.attempts, p.first_seen.elapsed())
            })
            .collect()
    });

    let mut to_remove_pending = Vec::new();
    let mut to_mark_known = Vec::new();

    for (new_hwnd, attempts, elapsed) in candidates {
        // Check whether IShellWindows has registered this window with a resolved folder yet.
        let entry = snapshot.iter().find(|e| e.hwnd == new_hwnd);
        let resolved = entry
            .map(|e| e.identity.comparison_key().is_some())
            .unwrap_or(false);

        if !resolved {
            // Give Explorer up to ~1.5s to finish registering the shell view.
            if elapsed > Duration::from_millis(1500) || attempts > 25 {
                to_remove_pending.push(new_hwnd);
                to_mark_known.push(new_hwnd);
            }
            continue;
        }

        let (action, skip) = plan_dedup_for_new_window(&snapshot, new_hwnd);
        if let Some(action) = action {
            activate_window(action.keep_hwnd);
            if close_window_safely(action.close_hwnd, &action.comparison_key) {
                println!(
                    "[dedup] Activated HWND {} and closed duplicate HWND {} ({})",
                    action.keep_hwnd, action.close_hwnd, action.folder_display
                );
            } else {
                println!(
                    "[safety] Skipped closing HWND {} after pre-close re-verification ({})",
                    action.close_hwnd, action.folder_display
                );
            }
            to_remove_pending.push(new_hwnd);
        } else if let Some(DedupSkip::MultiTabWindow {
            hwnd,
            tab_count,
            folder_display,
        }) = skip
        {
            println!(
                "[safety] Skipped duplicate HWND {} because it has {} tabs ({})",
                hwnd, tab_count, folder_display
            );
            to_remove_pending.push(new_hwnd);
            to_mark_known.push(new_hwnd);
        } else {
            // Unique new folder window: track it so future duplicates can match against it.
            to_remove_pending.push(new_hwnd);
            to_mark_known.push(new_hwnd);
        }
    }

    WATCH_STATE.with(|cell| {
        if let Some(state) = cell.borrow_mut().as_mut() {
            for hwnd in to_remove_pending {
                state.pending_new.remove(&hwnd);
            }
            for hwnd in to_mark_known {
                state.known_hwnds.insert(hwnd);
            }
        }
    });
}
