# Changelog

All notable changes to `explorer-dedupe` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [1.0.0] - 2026-12-24

### Added
- **Windows 11 tab-level deduplication & tab switching (`src/uia_tabs.rs`):** Detects duplicate tabs across and within multi-tab File Explorer windows, switches directly to the matching tab via UI Automation `SelectionItemPattern`, and safely closes individual duplicate tabs via `CloseButton` `InvokePattern` after verifying `ShellTabWindowClass` + `IShellWindows`.
- **Automatic tab watching:** `WatchSession` tracks open `(hwnd, tab_hwnd) -> folder` pairs to catch newly opened or navigated duplicate tabs automatically (while allowing fresh `Ctrl+T` `Home` tabs so new tabs can be opened freely).
- **Arrange Side by Side (`src/layout.rs`, `--arrange`):** Brings all open Explorer windows (including minimized/background ones) to the front with DWM invisible-border compensation, centering 1 window at ~1/5 screen area and stepping up smoothly for 2, 3, and 4+ windows.
- **Combine into Tabs (`--combine-tabs`):** Combines single-tab Explorer windows into one Windows 11 tabbed window using `Ctrl+T` + COM `Navigate2`, verifying each new tab before closing the original (skipping multi-tab source windows for safety).
- **Search Open Folders:** Live multi-word case-insensitive filter box and scrollable list inside the control window; double-click or press **Enter** to restore and jump directly to that window or tab.
- **Always-on-top compact bottom-left bar & resizable window:** Persisted option (`HKCU\Software\explorer-dedupe`) that minimizes to the taskbar while showing a compact `216 × 30 px` bar above the bottom-left corner (expanding on hover, single click, or taskbar click), remembers the window's last screen position and size (`WinX`/`WinY`/`WinW`/`WinH` with multi-monitor validation), and supports resizing with a responsive open-folders list.
- **Versioned title bar:** Displays `explorer-dedupe v1.0.0` (automatically synced with `Cargo.toml`).
- **GitHub Pages website (`site/` → `docs/`):** Static product website following `DESIGN.md` with light/dark themes, real v1.0.0 screenshots, and automated publishing via `scripts/publish-site.ps1`.
- **Per-user Windows 11 Setup installer (`installer/explorer-dedupe.iss`):** Inno Setup 6 installer (`explorer-dedupe-setup-1.0.0.exe`) requiring no admin rights, with Start Menu shortcuts, optional Windows startup task, and clean uninstallation.

### Fixed
- **Windows 11 pre-warmed hidden `CabinetWClass` windows:** Filtered enumeration and WinEvent hooks on `IsWindowVisible`, cleared HWNDs on `EVENT_OBJECT_HIDE`, and stopped marking unresolved HWNDs as permanently known on timeout so repeated `Win+E` presses are reliably deduplicated.
- **Multi-duplicate batch closing (`--dedup-now`):** Re-verifies all planned single-tab closes against one clean snapshot before posting `WM_CLOSE`, preventing `IShellWindows` index shifts mid-teardown from skipping subsequent duplicates.
- **UI responsiveness:** Eliminated `RefCell` borrows across synchronous Win32 `SendMessageW` calls and deferred `WM_ACTIVATE` folder refreshes to the timer tick.

## [0.1.0] - 2026-12-23

### Added
- Native Windows 11 File Explorer window enumeration via COM (`IShellWindows` → `IShellBrowser` → `IFolderView` → `IShellItem`) covering local drives, mapped network drives, UNC paths, OneDrive folders (without hydrating Files On-Demand placeholders), and virtual folders (`Home`, `Recycle Bin`, etc.).
- Path and virtual-folder identity normalization (`src/normalize.rs`) and pure deduplication/safety policy (`src/dedup.rs`) with unit test coverage.
- Automatic event-driven duplicate detection for newly opened Explorer windows (`SetWinEventHook` + STA message loop), restoring minimized windows and bringing the existing window to the foreground safely (`AttachThreadInput` RAII guard).
- Lightweight native Windows 11 taskbar window UI (`src/window.rs`) with **Remove Duplicate Windows Now**, **Pause / Resume**, **Start automatically with Windows (minimized)**, and single-instance mutex guard.
- Optional `--tray`, `--minimized`, `--watch`, `--list`, and `--dedup-now [--dry-run]` CLI modes.
- Custom multi-resolution overlapping-folders icon (`assets/explorer-dedupe.ico`, 16–256 px) embedded as Win32 resource ID `1`.

### Changed
- Renamed project and executable from `explorer-dedup` to `explorer-dedupe`.
