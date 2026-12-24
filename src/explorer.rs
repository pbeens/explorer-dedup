use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::mem::size_of;
use std::time::{Duration, Instant};

use windows::core::{Interface, BSTR, PWSTR, VARIANT};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IServiceProvider,
    CLSCTX_ALL, COINIT_APARTMENTTHREADED,
};
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_CONTROL,
};
use windows::Win32::UI::Shell::{
    IFolderView, IShellBrowser, IShellItem, IShellWindows, IWebBrowser2, SID_STopLevelBrowser,
    ShellWindows, SIGDN_DESKTOPABSOLUTEPARSING, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, DispatchMessageW, GetClassNameW, GetForegroundWindow, GetMessageW,
    GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, KillTimer,
    PostMessageW, SetForegroundWindow, SetTimer, SetWindowPos, ShowWindow, TranslateMessage,
    EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE, EVENT_OBJECT_SHOW,
    EVENT_SYSTEM_FOREGROUND, HWND_TOP, MSG, OBJID_WINDOW, SWP_SHOWWINDOW, SW_RESTORE,
    WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WM_CLOSE, WM_TIMER,
};

use crate::dedup::{
    count_tabs_per_hwnd, plan_dedup_all, plan_dedup_for_new_window, CloseTarget, DedupSkip,
    ExplorerEntry,
};
use crate::layout::{compute_tile_rects, TileRect};
use crate::normalize::{
    normalize_virtual_parsing_name, resolve_filesystem_identity, FolderIdentity,
};
use crate::uia_tabs::{close_tab_safely, select_tab_by_hwnd};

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

/// Returns true if `hwnd` is a visible top-level File Explorer window (ignoring Windows 11
/// pre-warmed hidden `CabinetWClass` windows).
pub fn is_visible_cabinet_window(hwnd: HWND) -> bool {
    is_cabinet_window(hwnd) && unsafe { IsWindowVisible(hwnd).as_bool() }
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
        if !is_visible_cabinet_window(hwnd) {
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

/// Restores/activates `target_hwnd` and, if `target_tab_hwnd` belongs to a multi-tab
/// Windows 11 Explorer window, switches directly to that tab via UI Automation.
pub fn activate_window_and_tab(target_hwnd: isize, target_tab_hwnd: isize, expected_title: &str) {
    activate_window(target_hwnd);
    if target_tab_hwnd != 0 {
        let _ = select_tab_by_hwnd(target_hwnd, target_tab_hwnd, expected_title);
    }
}

/// Checks against a fresh `snapshot` that `close_hwnd` still has exactly 1 tab
/// and still displays `expected_key`.
fn is_safe_to_close_in_snapshot(
    snapshot: &[ExplorerEntry],
    close_hwnd: isize,
    expected_key: &str,
) -> bool {
    let tab_counts = count_tabs_per_hwnd(snapshot);
    if tab_counts.get(&close_hwnd).copied().unwrap_or(0) != 1 {
        return false;
    }

    snapshot.iter().any(|e| {
        e.hwnd == close_hwnd && e.identity.comparison_key().as_deref() == Some(expected_key)
    })
}

/// Re-verifies right before closing that `close_hwnd` still has exactly 1 tab
/// and still displays `expected_key`, then posts `WM_CLOSE`.
pub fn close_window_safely(close_hwnd: isize, expected_key: &str) -> bool {
    let Ok(snapshot) = enumerate_explorer_windows() else {
        return false;
    };

    if !is_safe_to_close_in_snapshot(&snapshot, close_hwnd, expected_key) {
        return false;
    }

    let target = HWND(close_hwnd as *mut _);
    unsafe { PostMessageW(target, WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() }
}

// --- Event-driven Watch Loop (STA thread-local state) ---

const HOME_VIRTUAL_KEY: &str = "virtual:::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}";

struct WatchState {
    known_hwnds: HashSet<isize>,
    known_tabs: HashMap<(isize, isize), Option<String>>,
    pending_new: HashMap<isize, PendingWindow>,
    last_tab_scan: Instant,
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

    if event == EVENT_OBJECT_DESTROY || event == EVENT_OBJECT_HIDE {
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
        && is_visible_cabinet_window(hwnd)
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

    if dry_run {
        for action in &actions {
            let what = match action.close_target {
                CloseTarget::SingleTabWindow => "duplicate window",
                CloseTarget::TabInMultiTabWindow => "duplicate tab",
            };
            println!(
                "[dry-run] Would keep HWND {} and close {} HWND {} ({})",
                action.keep_hwnd, what, action.close_hwnd, action.folder_display
            );
        }
    } else if !actions.is_empty() {
        // 1. Re-verify all single-tab window closes against one clean snapshot *before*
        //    posting any WM_CLOSE, so IShellWindows index shifts during teardown can't hide siblings.
        let verify_snapshot = enumerate_explorer_windows()?;
        let mut kept_targets: Vec<(isize, isize, String)> = Vec::new();

        for action in &actions {
            match action.close_target {
                CloseTarget::SingleTabWindow => {
                    if is_safe_to_close_in_snapshot(
                        &verify_snapshot,
                        action.close_hwnd,
                        &action.comparison_key,
                    ) {
                        let target = HWND(action.close_hwnd as *mut _);
                        if unsafe { PostMessageW(target, WM_CLOSE, WPARAM(0), LPARAM(0)).is_ok() } {
                            summary.closed += 1;
                            kept_targets.push((
                                action.keep_hwnd,
                                action.keep_tab_hwnd,
                                action.keep_title.clone(),
                            ));
                            println!(
                                "[dedup] Kept HWND {} and closed duplicate window HWND {} ({})",
                                action.keep_hwnd, action.close_hwnd, action.folder_display
                            );
                        } else {
                            summary.skipped_reverify += 1;
                            println!(
                                "[safety] Failed to post WM_CLOSE to HWND {} ({})",
                                action.close_hwnd, action.folder_display
                            );
                        }
                    } else {
                        summary.skipped_reverify += 1;
                        println!(
                            "[safety] Skipped closing HWND {} after pre-close re-verification ({})",
                            action.close_hwnd, action.folder_display
                        );
                    }
                }
                CloseTarget::TabInMultiTabWindow => {
                    if close_tab_safely(
                        action.close_hwnd,
                        action.close_tab_hwnd,
                        &action.close_title,
                        &action.comparison_key,
                    ) {
                        summary.closed += 1;
                        kept_targets.push((
                            action.keep_hwnd,
                            action.keep_tab_hwnd,
                            action.keep_title.clone(),
                        ));
                        println!(
                            "[dedup] Kept HWND {} and closed duplicate tab in HWND {} ({})",
                            action.keep_hwnd, action.close_hwnd, action.folder_display
                        );
                        std::thread::sleep(Duration::from_millis(80));
                    } else {
                        summary.skipped_reverify += 1;
                        println!(
                            "[safety] Skipped closing tab in HWND {} after UIA verification ({})",
                            action.close_hwnd, action.folder_display
                        );
                    }
                }
            }
        }

        // Activate and select the kept window/tab once deduplication finishes.
        if let Some((keep_hwnd, keep_tab_hwnd, keep_title)) = kept_targets.last() {
            activate_window_and_tab(*keep_hwnd, *keep_tab_hwnd, keep_title);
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
        let known_tabs: HashMap<(isize, isize), Option<String>> = initial
            .iter()
            .filter(|e| e.tab_hwnd != 0)
            .map(|e| ((e.hwnd, e.tab_hwnd), e.identity.comparison_key()))
            .collect();

        WATCH_STATE.with(|cell| {
            *cell.borrow_mut() = Some(WatchState {
                known_hwnds,
                known_tabs,
                pending_new: HashMap::new(),
                last_tab_scan: Instant::now(),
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
                EVENT_OBJECT_HIDE,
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

    /// Re-seeds `known_hwnds` and `known_tabs` with all currently open Explorer windows/tabs.
    pub fn resync_known_windows() {
        if let Ok(entries) = enumerate_explorer_windows() {
            let known: HashSet<isize> = entries.iter().map(|e| e.hwnd).collect();
            let known_tabs: HashMap<(isize, isize), Option<String>> = entries
                .iter()
                .filter(|e| e.tab_hwnd != 0)
                .map(|e| ((e.hwnd, e.tab_hwnd), e.identity.comparison_key()))
                .collect();
            WATCH_STATE.with(|cell| {
                if let Some(state) = cell.borrow_mut().as_mut() {
                    state.known_hwnds = known;
                    state.known_tabs = known_tabs;
                    state.pending_new.clear();
                    state.last_tab_scan = Instant::now();
                }
            });
        }
    }

    /// Processes any newly detected visible `CabinetWClass` windows queued by the WinEvent hooks.
    /// Returns human-readable descriptions of any duplicate windows that were closed.
    pub fn process_pending() -> Vec<String> {
        process_pending_windows()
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

fn process_pending_windows() -> Vec<String> {
    let (has_pending, due_for_tab_scan) = WATCH_STATE.with(|cell| {
        cell.borrow()
            .as_ref()
            .map(|s| {
                (
                    !s.pending_new.is_empty(),
                    s.last_tab_scan.elapsed() >= Duration::from_millis(500),
                )
            })
            .unwrap_or((false, false))
    });

    if !has_pending && !due_for_tab_scan {
        return Vec::new();
    }

    let Ok(mut snapshot) = enumerate_explorer_windows() else {
        return Vec::new();
    };

    let mut closed_messages = Vec::new();

    if has_pending {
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
                // Give Explorer up to ~2.5s to finish registering the shell view.
                // Never mark an unresolved window as known: if it becomes visible/registered later,
                // future WinEvent notifications should still inspect it.
                if elapsed > Duration::from_millis(2500) || attempts > 40 {
                    to_remove_pending.push(new_hwnd);
                }
                continue;
            }

            let (action, skip) = plan_dedup_for_new_window(&snapshot, new_hwnd);
            if let Some(action) = action {
                activate_window_and_tab(action.keep_hwnd, action.keep_tab_hwnd, &action.keep_title);
                if close_window_safely(action.close_hwnd, &action.comparison_key) {
                    println!(
                        "[dedup] Activated HWND {} and closed duplicate HWND {} ({})",
                        action.keep_hwnd, action.close_hwnd, action.folder_display
                    );
                    closed_messages.push(format!(
                        "Focused existing {} (closed duplicate)",
                        action.folder_display
                    ));
                    // Remove the closed window from the in-memory snapshot so rapid back-to-back
                    // duplicates in the same batch cannot select it as `keep_hwnd`.
                    snapshot.retain(|e| e.hwnd != action.close_hwnd);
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

    // Periodic lightweight tab scan: catches newly opened or navigated duplicate tabs
    // inside existing multi-tab Explorer windows.
    if due_for_tab_scan {
        let prev_tabs = WATCH_STATE.with(|cell| {
            let mut borrow = cell.borrow_mut();
            if let Some(state) = borrow.as_mut() {
                state.last_tab_scan = Instant::now();
                state.known_tabs.clone()
            } else {
                HashMap::new()
            }
        });

        let tab_counts = count_tabs_per_hwnd(&snapshot);
        let mut closed_tabs: HashSet<(isize, isize)> = HashSet::new();

        for entry in &snapshot {
            if entry.tab_hwnd == 0 {
                continue;
            }
            let Some(key) = entry.identity.comparison_key() else {
                continue;
            };
            let tab_id = (entry.hwnd, entry.tab_hwnd);
            let prev_key = prev_tabs.get(&tab_id);

            let is_new_tab = prev_key.is_none();
            let navigated_to_new_folder = matches!(prev_key, Some(old) if old.as_deref() != Some(key.as_str()));

            if !is_new_tab && !navigated_to_new_folder {
                continue;
            }

            let tabs_in_window = tab_counts.get(&entry.hwnd).copied().unwrap_or(0);

            // Allow Ctrl+T to open a fresh Home tab inside a multi-tab window so users can
            // type a path or click a folder; once it navigates to an already-open folder,
            // it will be caught immediately.
            if is_new_tab && tabs_in_window > 1 && key == HOME_VIRTUAL_KEY {
                continue;
            }

            // Look for an *existing* (already known, not just closed) tab/window with the same folder.
            let existing = snapshot.iter().find(|other| {
                let other_id = (other.hwnd, other.tab_hwnd);
                other_id != tab_id
                    && !closed_tabs.contains(&other_id)
                    && other.identity.comparison_key().as_deref() == Some(key.as_str())
            });

            let Some(keep) = existing else {
                continue;
            };

            let closed_ok = if tabs_in_window > 1 {
                close_tab_safely(entry.hwnd, entry.tab_hwnd, &entry.title, &key)
            } else {
                close_window_safely(entry.hwnd, &key)
            };

            if closed_ok {
                closed_tabs.insert(tab_id);
                activate_window_and_tab(keep.hwnd, keep.tab_hwnd, &keep.title);
                let display = entry.identity.display_label();
                println!(
                    "[dedup] Activated HWND {} and closed duplicate tab in HWND {} ({})",
                    keep.hwnd, entry.hwnd, display
                );
                closed_messages.push(format!("Focused existing {display} (closed duplicate tab)"));
            }
        }

        // Update known_tabs to reflect the current open tabs (excluding any just closed).
        let updated_tabs: HashMap<(isize, isize), Option<String>> = snapshot
            .iter()
            .filter(|e| e.tab_hwnd != 0 && !closed_tabs.contains(&(e.hwnd, e.tab_hwnd)))
            .map(|e| ((e.hwnd, e.tab_hwnd), e.identity.comparison_key()))
            .collect();

        WATCH_STATE.with(|cell| {
            if let Some(state) = cell.borrow_mut().as_mut() {
                state.known_tabs = updated_tabs;
            }
        });
    }

    closed_messages
}

// --- Window Arrangement & Tab Combination ---

/// Arranges all visible File Explorer windows side by side (or in a smart grid for 4+ windows)
/// across the work area of the monitor containing `anchor_hwnd` (or the first Explorer window).
pub fn arrange_windows_side_by_side(anchor_hwnd: isize) -> windows::core::Result<usize> {
    let entries = enumerate_explorer_windows()?;
    let mut unique_hwnds: Vec<isize> = Vec::new();
    for entry in &entries {
        if !unique_hwnds.contains(&entry.hwnd) {
            unique_hwnds.push(entry.hwnd);
        }
    }

    if unique_hwnds.is_empty() {
        return Ok(0);
    }

    let monitor_anchor = if anchor_hwnd != 0 {
        HWND(anchor_hwnd as *mut _)
    } else {
        HWND(unique_hwnds[0] as *mut _)
    };

    let hmonitor = unsafe { MonitorFromWindow(monitor_anchor, MONITOR_DEFAULTTONEAREST) };
    let mut mi = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if !unsafe { GetMonitorInfoW(hmonitor, &mut mi).as_bool() } {
        return Err(windows::core::Error::from_win32());
    }

    let work_area = TileRect {
        left: mi.rcWork.left,
        top: mi.rcWork.top,
        width: mi.rcWork.right - mi.rcWork.left,
        height: mi.rcWork.bottom - mi.rcWork.top,
    };

    let rects = compute_tile_rects(work_area, unique_hwnds.len());

    // Attach to the current foreground thread so Windows 11 allows bringing *all* arranged
    // Explorer windows (including minimized or background ones) in front of other apps.
    let foreground = unsafe { GetForegroundWindow() };
    let fore_tid = if !foreground.0.is_null() {
        unsafe { GetWindowThreadProcessId(foreground, None) }
    } else {
        0
    };
    let _thread_guard = ThreadInputGuard::attach(fore_tid);

    for (&raw_hwnd, rect) in unique_hwnds.iter().zip(rects.iter()) {
        let hwnd = HWND(raw_hwnd as *mut _);
        unsafe {
            if IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
        }

        // Compensate for Windows 11 invisible DWM resize borders so tiled windows sit flush.
        let (pad_left, pad_top, pad_right, pad_bottom) = invisible_dwm_border_padding(hwnd);
        let x = rect.left - pad_left;
        let y = rect.top - pad_top;
        let w = (rect.width + pad_left + pad_right).max(200);
        let h = (rect.height + pad_top + pad_bottom).max(160);

        unsafe {
            let _ = SetWindowPos(hwnd, HWND_TOP, x, y, w, h, SWP_SHOWWINDOW);
            let _ = BringWindowToTop(hwnd);
            let _ = SetForegroundWindow(hwnd);
        }
    }

    Ok(unique_hwnds.len())
}

fn invisible_dwm_border_padding(hwnd: HWND) -> (i32, i32, i32, i32) {
    let mut win_rect = RECT::default();
    let mut frame_rect = RECT::default();

    let got_win = unsafe { GetWindowRect(hwnd, &mut win_rect).is_ok() };
    let got_frame = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut frame_rect as *mut RECT as *mut _,
            size_of::<RECT>() as u32,
        )
        .is_ok()
    };

    if got_win && got_frame {
        let left = (frame_rect.left - win_rect.left).max(0);
        let top = (frame_rect.top - win_rect.top).max(0);
        let right = (win_rect.right - frame_rect.right).max(0);
        let bottom = (win_rect.bottom - frame_rect.bottom).max(0);
        (left, top, right, bottom)
    } else {
        (0, 0, 0, 0)
    }
}

/// Summary of a `combine_windows_into_tabs` operation.
#[derive(Debug, Default, Clone, Copy)]
pub struct CombineSummary {
    pub combined: usize,
    pub deduplicated: usize,
    pub skipped_multi_tab: usize,
    pub skipped_failed: usize,
}

fn navigation_target_for_identity(identity: &FolderIdentity) -> Option<String> {
    match identity {
        FolderIdentity::FileSystem { display, .. } => Some(display.clone()),
        FolderIdentity::Virtual { parsing_name, .. } => {
            if parsing_name.starts_with("::") {
                Some(format!("shell:{parsing_name}"))
            } else {
                Some(parsing_name.clone())
            }
        }
        FolderIdentity::Unknown => None,
    }
}

fn send_ctrl_t() {
    const VK_T: VIRTUAL_KEY = VIRTUAL_KEY(0x54);
    let inputs = [
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_CONTROL,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_T,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_T,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: VK_CONTROL,
                    dwFlags: KEYEVENTF_KEYUP,
                    ..Default::default()
                },
            },
        },
    ];
    unsafe {
        let _ = SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

fn navigate_explorer_tab(target_hwnd: isize, tab_hwnd: isize, target_url: &str) -> bool {
    let Ok(shell_windows): windows::core::Result<IShellWindows> =
        (unsafe { CoCreateInstance(&ShellWindows, None, CLSCTX_ALL) })
    else {
        return false;
    };
    let Ok(count) = (unsafe { shell_windows.Count() }) else {
        return false;
    };

    for i in 0..count {
        let Ok(item_disp) = (unsafe { shell_windows.Item(&VARIANT::from(i)) }) else {
            continue;
        };
        let Ok(browser) = item_disp.cast::<IWebBrowser2>() else {
            continue;
        };
        let Ok(raw_hwnd) = (unsafe { browser.HWND() }) else {
            continue;
        };
        if raw_hwnd.0 as isize != target_hwnd {
            continue;
        }
        let Ok(sp) = browser.cast::<IServiceProvider>() else {
            continue;
        };
        let Ok(shell_browser) = (unsafe { sp.QueryService::<IShellBrowser>(&SID_STopLevelBrowser) })
        else {
            continue;
        };
        let Ok(cur_tab) = (unsafe { shell_browser.GetWindow() }) else {
            continue;
        };
        if cur_tab.0 as isize != tab_hwnd {
            continue;
        }

        let url = VARIANT::from(BSTR::from(target_url));
        let empty = VARIANT::default();
        return unsafe {
            browser
                .Navigate2(&url, Some(&empty), Some(&empty), Some(&empty), Some(&empty))
                .is_ok()
        };
    }

    false
}

/// Combines single-tab File Explorer windows into one Windows 11 tabbed window.
///
/// Safety guarantees:
/// - Prefers an already-multi-tab window as the target; skips other multi-tab windows.
/// - Opens a new tab in the target window (`Ctrl+T`), navigates it via COM (`Navigate2`),
///   and verifies in `IShellWindows` that the new tab displays the exact expected folder
///   before closing the original window.
pub fn combine_windows_into_tabs() -> windows::core::Result<CombineSummary> {
    let entries = enumerate_explorer_windows()?;
    let tab_counts = count_tabs_per_hwnd(&entries);

    let mut unique_hwnds: Vec<isize> = Vec::new();
    for entry in &entries {
        if !unique_hwnds.contains(&entry.hwnd) {
            unique_hwnds.push(entry.hwnd);
        }
    }

    let mut summary = CombineSummary::default();
    if unique_hwnds.len() < 2 {
        return Ok(summary);
    }

    // Prefer an already-multi-tab window as the target; otherwise use the first window.
    let target_hwnd = unique_hwnds
        .iter()
        .copied()
        .find(|h| tab_counts.get(h).copied().unwrap_or(0) > 1)
        .unwrap_or(unique_hwnds[0]);

    let mut target_keys: HashSet<String> = entries
        .iter()
        .filter(|e| e.hwnd == target_hwnd)
        .filter_map(|e| e.identity.comparison_key())
        .collect();

    struct SourcePlan {
        hwnd: isize,
        key: String,
        nav_target: String,
        already_in_target: bool,
    }

    let mut plans: Vec<SourcePlan> = Vec::new();
    for &hwnd in &unique_hwnds {
        if hwnd == target_hwnd {
            continue;
        }
        let tabs = tab_counts.get(&hwnd).copied().unwrap_or(0);
        if tabs > 1 {
            summary.skipped_multi_tab += 1;
            continue;
        }
        let Some(entry) = entries.iter().find(|e| e.hwnd == hwnd) else {
            continue;
        };
        let (Some(key), Some(nav_target)) = (
            entry.identity.comparison_key(),
            navigation_target_for_identity(&entry.identity),
        ) else {
            summary.skipped_failed += 1;
            continue;
        };

        let already_in_target = target_keys.contains(&key);
        target_keys.insert(key.clone());
        plans.push(SourcePlan {
            hwnd,
            key,
            nav_target,
            already_in_target,
        });
    }

    if plans.is_empty() {
        return Ok(summary);
    }

    activate_window(target_hwnd);
    std::thread::sleep(Duration::from_millis(80));

    for plan in plans {
        if plan.already_in_target {
            if close_window_safely(plan.hwnd, &plan.key) {
                summary.deduplicated += 1;
            } else {
                summary.skipped_failed += 1;
            }
            continue;
        }

        // Snapshot existing tabs on target_hwnd before pressing Ctrl+T.
        let before_tabs: HashSet<isize> = enumerate_explorer_windows()
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.hwnd == target_hwnd && e.tab_hwnd != 0)
            .map(|e| e.tab_hwnd)
            .collect();

        activate_window(target_hwnd);
        std::thread::sleep(Duration::from_millis(50));
        send_ctrl_t();

        // Wait up to 2.0s for the new tab to register in IShellWindows.
        let mut new_tab_hwnd: Option<isize> = None;
        let tab_wait_start = Instant::now();
        while tab_wait_start.elapsed() < Duration::from_millis(2000) {
            std::thread::sleep(Duration::from_millis(50));
            if let Ok(snap) = enumerate_explorer_windows() {
                if let Some(found) = snap.iter().find(|e| {
                    e.hwnd == target_hwnd && e.tab_hwnd != 0 && !before_tabs.contains(&e.tab_hwnd)
                }) {
                    new_tab_hwnd = Some(found.tab_hwnd);
                    break;
                }
            }
        }

        let Some(tab_hwnd) = new_tab_hwnd else {
            summary.skipped_failed += 1;
            continue;
        };

        // Check if the new tab already opened on the target folder (e.g., Home).
        let mut verified = enumerate_explorer_windows()
            .unwrap_or_default()
            .iter()
            .any(|e| {
                e.hwnd == target_hwnd
                    && e.tab_hwnd == tab_hwnd
                    && e.identity.comparison_key().as_deref() == Some(plan.key.as_str())
            });

        if !verified {
            if !navigate_explorer_tab(target_hwnd, tab_hwnd, &plan.nav_target) {
                summary.skipped_failed += 1;
                continue;
            }

            // Wait up to 2.5s for the new tab to resolve to the exact expected folder key.
            let nav_start = Instant::now();
            while nav_start.elapsed() < Duration::from_millis(2500) {
                std::thread::sleep(Duration::from_millis(60));
                if let Ok(snap) = enumerate_explorer_windows() {
                    if snap.iter().any(|e| {
                        e.hwnd == target_hwnd
                            && e.tab_hwnd == tab_hwnd
                            && e.identity.comparison_key().as_deref() == Some(plan.key.as_str())
                    }) {
                        verified = true;
                        break;
                    }
                }
            }
        }

        if verified && close_window_safely(plan.hwnd, &plan.key) {
            summary.combined += 1;
        } else {
            summary.skipped_failed += 1;
        }
    }

    activate_window(target_hwnd);
    Ok(summary)
}
