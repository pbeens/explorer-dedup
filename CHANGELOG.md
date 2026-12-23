# Changelog

All notable changes to `explorer-dedupe` are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-12-23

### Added
- Native Windows 11 File Explorer window enumeration via COM (`IShellWindows` → `IShellBrowser` → `IFolderView` → `IShellItem`) covering local drives, mapped network drives, UNC paths, OneDrive folders (without hydrating Files On-Demand placeholders), and virtual folders (`Home`, `Recycle Bin`, etc.).
- Path and virtual-folder identity normalization (`src/normalize.rs`) and pure deduplication/safety policy (`src/dedup.rs`) with unit test coverage.
- Automatic event-driven duplicate detection for newly opened Explorer windows (`SetWinEventHook` + STA message loop), restoring minimized windows and bringing the existing window to the foreground safely (`AttachThreadInput` RAII guard).
- Pre-close safety re-verification ensuring a window is **never** closed if it displays a different folder, an unresolved (`Unknown`) folder, or multiple Windows 11 tabs (`tab_count > 1`).
- Lightweight native Windows 11 taskbar window UI (`src/window.rs`) with:
  - Live status and result feedback
  - **Remove Duplicate Windows Now** button (on-demand cleanup)
  - **Pause Watching / Resume Watching** toggle
  - **Start automatically with Windows (minimized)** checkbox (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`)
  - Single-instance guard (`CreateMutexW`) that activates the existing window on relaunch
- Optional `--tray`, `--minimized`, `--watch`, `--list`, and `--dedup-now [--dry-run]` CLI modes.
- Custom multi-resolution overlapping-folders icon (`assets/explorer-dedupe.ico`, 16–256 px) embedded as Win32 resource ID `1`.

### Changed
- Renamed project and executable from `explorer-dedup` to `explorer-dedupe`.
