# src/

Rust application source code for `explorer-dedupe` using native Windows 11 APIs via Microsoft's `windows` (`windows-rs`) crate.

## Module Layout

- `main.rs` — Entrypoint, GUI subsystem setup with parent-console attach for CLI flags, and mode dispatch (taskbar window default, `--minimized`, `--tray`, `--watch`, `--list`, `--dedup-now [--dry-run]`).
- `window.rs` — Default native Windows 11 taskbar window UI (embedded icon, status/result labels, Remove Duplicate Windows Now, Pause/Resume, Start with Windows checkbox, Exit).
- `tray.rs` — Optional Windows 11 system tray host (`--tray`, `Shell_NotifyIconW`, `TaskbarCreated` recovery) and shared `CreateMutexW` single-instance guard.
- `startup.rs` — Per-user Windows startup integration (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, launching `--minimized`).
- `normalize.rs` — Pure and OS-assisted folder identity and path normalization (filesystem paths, symlinks/junctions, UNC/mapped drives, OneDrive-safe metadata resolution, virtual folders).
- `dedup.rs` — Pure deduplication policy, duplicate grouping, and safety-gate enforcement (never match `Unknown`, never close multi-tab windows with `tab_count > 1`).
- `explorer.rs` — Native Win32/COM adapter (`IShellWindows`, `IShellBrowser`, `IShellItem`, `SetWinEventHook`, foreground restore/activation, and safe `WM_CLOSE`).

## Conventions

- Keep pure business logic (`normalize.rs`, `dedup.rs`) cleanly separated from `unsafe` Win32/COM FFI (`explorer.rs`) so core rules remain unit-testable with `cargo test`.
- Wrap Win32/COM resource lifetimes (COM initialization, `AttachThreadInput`, `UnhookWinEvent`, file handles) in RAII drop guards.
- Enforce the safety invariant before every close: never close a window showing a different folder, an `Unknown` folder, or more than one tab.
