# Windows 11 File Explorer API Investigation

*Date:* 2026-12-23  
*Target OS verified on:* Windows 11 Build 26300 (26H2)

This document summarizes the Milestone 0.1 technical investigation into how `explorer-dedupe` can reliably detect, compare, activate, and safely close duplicate File Explorer windows on Windows 11 using only native Windows APIs (no Explorer code injection and no Windows system file modifications).

---

## 1. Principal Architectural Question: Pre-Creation Interception vs. Post-Creation Resolution

### Can we intercept folder opens *before* Explorer creates a window?

**Short answer: Not universally or safely under our constraints.**

The mechanisms that exist in Windows for pre-creation interception each violate our core principles or have major coverage gaps:

1. **Explorer DLL injection / API hooking** (e.g., hooking `ShellExecuteExW`, `SHOpenFolderAndSelectItems`, or internal Explorer COM factories):
   - Violates the project's explicit non-negotiable constraint against injecting code into `explorer.exe`.
   - High maintenance risk across Windows 11 updates and frequent antivirus false positives.
2. **`IShellExecuteHook` COM extension:**
   - Deprecated since Windows Vista and disabled by default on modern Windows unless a legacy policy (`EnableShellExecuteHooks`) is enabled.
   - Loads a DLL in-process into `explorer.exe` and other callers (violating the no-injection principle).
3. **Registry shell verb override (`HKCU\Software\Classes\Directory\shell` / `Drive\shell`):**
   - Replaces the default folder open verb with a custom launcher before `explorer.exe` runs.
   - **Major gaps:** Misses `Win+E`, taskbar/Start pins, direct `explorer.exe <path>` invocations, `explorer.exe /select,<file>`, and apps calling `SHOpenFolderAndSelectItems`.
   - **Risk:** If the utility is disabled, moved, or uninstalled improperly, folder opening across the user session breaks.

### Recommended Architecture: Event-Driven Post-Creation Detection & Resolution

Use **out-of-process, event-driven Windows Shell and Win32 monitoring** to detect a newly created (or navigated) Explorer window immediately, identify any existing window showing the same canonical folder, activate/restore the existing window, and safely close the duplicate:

- **Primary event source:** COM `IShellWindows` (`CLSID_ShellWindows`) + `DShellWindowsEvents` (`WindowRegistered`, `WindowRevoked`) via `IConnectionPoint`.
- **Fast visual-latency complement (optional):** `SetWinEventHook` (`WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS`) on `EVENT_OBJECT_SHOW` / `EVENT_OBJECT_CREATE` filtered to `CabinetWClass` to trigger an immediate check without polling.
- **Navigation monitoring (optional / configurable):** `DWebBrowserEvents2::NavigateComplete2` per registered window if deduplication should also trigger when a user navigates an already-open window into a folder already shown elsewhere.

**Honest trade-off:** Because detection occurs post-creation, a duplicate window may briefly appear for ~20–100 ms before being closed and replaced by the existing window. This is the cleanest, safest, zero-injection architecture supported by Windows 11.

---

## 2. Enumerating Explorer Windows & Extracting Folder Identity

### Live Verification on Windows 11 (26H2)

A read-only probe of `Shell.Application` / `IShellWindows` on Windows 11 Build 26300 confirmed:
- All open File Explorer windows are returned reliably by `IShellWindows` (`Name = "File Explorer"`).
- Standard local and OneDrive-synced folders expose `LocationURL` as `file:///...` URIs.
- **Virtual folders** such as `Home` and `Recycle Bin` return an **empty `LocationURL`** (`""`), proving that `LocationURL` alone is not sufficient.

### Reliable Window Filtering

Always verify each `IShellWindows` item's top-level `HWND` (`IWebBrowser2::get_HWND`) using `GetClassNameW`:
- Accept only `CabinetWClass` (File Explorer windows).
- Ignore Internet Explorer instances, desktop shell views (`Progman` / `WorkerW`), or non-Explorer COM registrants.

### Canonical Folder Extraction Chain (COM)

Instead of relying solely on `IWebBrowser2::get_LocationURL`, query the shell item directly:

1. From the `IShellWindows` item (`IDispatch` / `IWebBrowser2`), query `IServiceProvider`.
2. Call `IServiceProvider::QueryService(SID_STopLevelBrowser, IID_IShellBrowser)` -> `IShellBrowser`.
3. Call `IShellBrowser::QueryActiveShellView()` -> `IShellView`.
4. Query `IFolderView` (or `IFolderView2`) -> `IPersistFolder2::GetCurFolder()` -> absolute `PIDL` (`PIDLIST_ABSOLUTE`), or `IFolderView::GetFolder(IID_IShellItem)` -> `IShellItem`.
5. From `IShellItem`:
   - Try `GetDisplayName(SIGDN_FILESYSPATH)` for filesystem folders.
   - Fall back to `GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)` for virtual folders (e.g., `::{645FF040-5081-101B-9F08-00AA002F954E}` for Recycle Bin, `shell:::{f874310e-b6b7-47dc-bc84-b9e6b38f5903}` for Home).
   - Keep the raw `PIDL` as a fallback for `ILIsEqual` when needed.

**Safety rule:** If a window's folder identity cannot be resolved unambiguously (for example, mid-initialization or an opaque namespace extension with an empty parsing name), treat its identity as **Unknown** and **never** consider it a duplicate.

---

## 3. Path Normalization & Edge Cases

To compare two folders accurately without false positives:

| Case | Handling Strategy |
| --- | --- |
| **Case & separators** | Normalize `/` -> `\`, collapse duplicate separators (preserving leading `\\` for UNC), strip trailing `\` (except drive roots like `C:\`), and compare with `CompareStringOrdinal(..., TRUE)` (Windows case-insensitive ordinal comparison). |
| **Symlinks & junctions** | Open directory handle with `CreateFileW(path, 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL)` and call `GetFinalPathNameByHandleW(..., FILE_NAME_NORMALIZED)`. Strip `\\?\` (and convert `\\?\UNC\` to `\\`). |
| **OneDrive (Files On-Demand)** | Using `dwDesiredAccess = 0` with `FILE_FLAG_BACKUP_SEMANTICS` queries directory metadata without hydrating cloud-only files. If a path is offline or inaccessible, fall back gracefully to normalized `SIGDN_FILESYSPATH` string comparison. |
| **Mapped network drives vs. UNC** | `GetFinalPathNameByHandleW` resolves mapped drives (e.g., `Z:\Team`) to `\\?\UNC\server\share\Team`; `WNetGetConnectionW` can serve as a fallback if handle opening fails due to transient network issues. |
| **Virtual folders** | Compare normalized `SIGDN_DESKTOPABSOLUTEPARSING` strings (case-insensitive) or `ILIsEqual` on PIDLs. Optionally allow users to configure whether virtual folders like `Home` or `This PC` should be deduplicated. |
| **Search results / ZIP folders** | Virtual/container views have distinct PIDLs/parsing names; avoid collapsing distinct search views into their parent folder. |

---

## 4. Activating & Restoring the Existing Window

On Windows 11, a background process calling `SetForegroundWindow` directly is often blocked by the foreground lock (`SPI_SETFOREGROUNDLOCKTIMEOUT`), causing only a flashing taskbar icon.

### Reliable Activation Sequence

1. Check `IsIconic(targetHwnd)`. If minimized, call `ShowWindow(targetHwnd, SW_RESTORE)` (this preserves the window's original monitor and placement in multi-monitor setups).
2. If `GetForegroundWindow() != targetHwnd`:
   - Retrieve `foreThread = GetWindowThreadProcessId(GetForegroundWindow(), nullptr)` and `curThread = GetCurrentThreadId()`.
   - Temporarily attach input queues with `AttachThreadInput(curThread, foreThread, TRUE)` inside a guaranteed cleanup guard (`finally` / RAII drop guard).
   - Call `BringWindowToTop(targetHwnd)` and `SetForegroundWindow(targetHwnd)`.
   - Immediately detach with `AttachThreadInput(curThread, foreThread, FALSE)`.

Because the user has just initiated an Explorer window open, the newly created Explorer window is typically the current foreground window—making the handoff to the existing Explorer window clean and natural.

---

## 5. Windows 11 File Explorer Tabs: Capabilities & Critical Safety Limits

### How Tabs Appear in `IShellWindows`

On Windows 11, each tab inside a tabbed `CabinetWClass` window registers as its **own separate entry** in `IShellWindows`, all sharing the **same top-level `CabinetWClass` `HWND`**.
- Each entry's `IShellBrowser::GetWindow(&tabHwnd)` returns the child `ShellTabWindowClass` `HWND` corresponding to that tab.
- The active tab's `ShellTabWindowClass` HWND can be matched against the top-level window's active `ShellTabWindowClass` child control.

### Critical Safety Trap

- Calling `PostMessageW(hwnd, WM_CLOSE, 0, 0)` on `CabinetWClass` or calling `IWebBrowser2::Quit()` closes the **entire File Explorer window (all tabs)**.
- Sending `WM_CLOSE` directly to `ShellTabWindowClass` is undocumented and unreliable on WinUI/XAML-backed Windows 11 Explorer tabs.
- Therefore, blindly closing a duplicate `HWND` when that window has more than one tab would **violate the core safety invariant** ("Never close an Explorer window displaying a different folder").

### Safe Phased Strategy

1. **Milestones 0.1–0.3 (Core Window Deduplication):**
   - Group `IShellWindows` entries by top-level `CabinetWClass` `HWND`.
   - **Safety gate:** Only close a duplicate window with `WM_CLOSE` if `tab_count(duplicate_hwnd) == 1`. If a window has multiple tabs, **never** send `WM_CLOSE` to the top-level frame.
2. **Milestone 0.5 (Windows 11 Tab Support — Feasibility & Scope):**
   - Use **Microsoft UI Automation (`IUIAutomation`)** to inspect the tab strip inside `CabinetWClass`:
     - Select/activate an existing tab in a multi-tab window (`ISelectionItemProvider::Select`).
     - Close a single duplicate tab via its tab-item close button (`IInvokeProvider::Invoke`) rather than `WM_CLOSE` on the window.
   - Document any Windows 11 version sensitivity (UIA element names/automation IDs can vary across Explorer updates and locales) and always fail safe (never close if the exact tab cannot be verified).
