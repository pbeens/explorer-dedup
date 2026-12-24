# explorer-dedupe v1.0.0

First full public Windows 11 release of **explorer-dedupe** — a lightweight native Rust utility that keeps File Explorer clean by preventing duplicate windows and tabs, arranging folders cleanly, combining windows into tabs, and letting you search open folders instantly.

## Download & Install

1. Download **`explorer-dedupe-setup-1.0.0.exe`** (2.1 MB, Windows 11 x64).
2. Run the installer — it installs per-user into `%LOCALAPPDATA%\Programs\explorer-dedupe` with **no administrator rights required**, creates Start Menu shortcuts, and includes a clean uninstaller in **Settings → Apps**.
3. Optionally check **Start automatically with Windows (minimized)** during setup (or toggle it anytime inside the app).

> **Note on Windows SmartScreen:** Because this release is not code-signed yet, Windows SmartScreen may show a warning on first run. You can verify the SHA-256 checksum below or build directly from source with `cargo build --release`.

## What's Included in v1.0.0

- **Automatic window & Windows 11 tab deduplication:** Watches for newly opened Explorer windows and newly opened or navigated tabs using native Win32 hooks, COM (`IShellWindows`), and Windows UI Automation (`IUIAutomation`). Zero Explorer DLL injection.
- **Safety-first closing:** Re-verifies every duplicate immediately before closing — closes single-tab duplicate windows via `WM_CLOSE`, closes duplicate tabs individually via UI Automation (`CloseButton`) after verifying the active `ShellTabWindowClass` handle, and switches straight to the existing tab. Never closes a window or tab showing a different folder (even when two different folders share the same short name like `release`).
- **Accurate folder matching:** Normalizes local drives, mapped network drives, UNC shares, OneDrive folders (without hydrating Files On-Demand placeholders), and virtual folders (`Home`, `Recycle Bin`, etc.).
- **Arrange Side by Side:** Restores and brings all open Explorer windows (including minimized/background ones) to the front with DWM border compensation — centered at ~1/5 screen for 1 window, scaling smoothly for 2, 3, and 4+ windows.
- **Combine into Tabs:** Merges single-tab Explorer windows into one Windows 11 tabbed window, verifying each new tab in `IShellWindows` before closing the original.
- **Search Open Folders:** Live multi-term filter box inside the app; double-click or press **Enter** to restore and switch straight to that Explorer window or background tab.
- **Always-on-top compact bar (bottom-left) & resizable window:** Optional persisted mode that minimizes to the taskbar and shows a sleek bar resting just above the bottom-left corner (popping open on hover, single click, or clicking the taskbar icon). Remembers your last window position and size across restarts and expansions, and lets you resize the window freely to view long folder lists.
- **CLI & tray modes:** Supports `--minimized`, `--tray`, `--dedup-now`, `--dedup-now --dry-run`, `--arrange`, `--combine-tabs`, `--list`, and `--watch`.

## Known Limitations

- **Pre-existing duplicates:** Automatic watch mode detects newly opened Explorer windows as well as newly opened or navigated duplicate tabs (leaving fresh `Ctrl+T` `Home` tabs alone so you can open a new tab and navigate freely). Use **Remove Duplicate Windows Now** (or `--dedup-now`) to clean up duplicates opened before launch.

## SHA-256 Checksum

```text
f3261a7e612ae037e4c66dff9da670e59a8dd57aa3d9493c496a37570cdfc27c  explorer-dedupe-setup-1.0.0.exe
```
