# explorer-dedupe

A lightweight Windows 11 background utility that prevents duplicate File Explorer windows and tabs from displaying the same folder — plus quick tools to arrange windows side by side, combine open windows into tabs, and search open folders.

When you open a folder that is already displayed in an existing File Explorer window or tab, `explorer-dedupe` activates that window (restoring it if minimized and switching directly to the matching tab) and safely closes the duplicate.

![explorer-dedupe v1.0.0 control window](assets/screenshot-main.png)

## Status

**Current release:** **v1.0.0** (Rust + native Windows 11 APIs).

`explorer-dedupe` ships as a per-user Windows 11 Setup installer ([`releases/1.0.0/explorer-dedupe-setup-1.0.0.exe`](releases/1.0.0/explorer-dedupe-setup-1.0.0.exe), ~2.1 MB, no admin rights required) wrapping a ~260 KB native executable.

## Features

- **Automatic window & Windows 11 tab deduplication:** Watches newly opened Explorer windows and newly opened or navigated tabs via Win32 event hooks, COM (`IShellWindows`), and UI Automation (`IUIAutomation`) — zero Explorer DLL injection.
- **Safety-first closing:** Re-verifies every duplicate immediately before closing and **never** closes a window or tab displaying a different folder (even when two different folders share the same short name).
- **Arrange Side by Side:** Pulls all open Explorer windows (including minimized/background ones) to the front with DWM border compensation — centered at ~1/5 screen for 1 window, scaling smoothly for 2, 3, and 4+ windows.
- **Combine into Tabs:** Merges single-tab Explorer windows into one Windows 11 tabbed window with per-tab `IShellWindows` verification before closing originals.
- **Search Open Folders:** Live multi-term filter box; double-click or press **Enter** to restore and jump straight to any open window or background tab.
- **Always-on-top compact bar (bottom-left):** Optional persisted mode that collapses the window into a compact bar resting just above the bottom-left of the taskbar and pops open on hover or single click.
- **Start automatically with Windows (minimized):** Per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` toggle with no admin rights needed.

## Installing & Running

1. Download and run the per-user Windows 11 installer: [`releases/1.0.0/explorer-dedupe-setup-1.0.0.exe`](releases/1.0.0/explorer-dedupe-setup-1.0.0.exe) (installs to `%LOCALAPPDATA%\Programs\explorer-dedupe` without admin rights, adds Start Menu shortcuts, and uninstalls cleanly from **Settings → Apps**).
2. Or build from source (see [Compiling](#compiling)) and launch `target\release\explorer-dedupe.exe`.
3. Minimize the window to keep it on the taskbar, or check **Always-on-top compact bar (bottom-left; hover or click)** to dock it just above the bottom-left corner of the taskbar.

### Command-Line Options

You can run via `cargo run -- [OPTIONS]` during development, or invoke `explorer-dedupe.exe [OPTIONS]` from PowerShell/CMD:

| Command | What It Does |
| --- | --- |
| `explorer-dedupe.exe` | **Taskbar window mode (default):** Runs as a lightweight native window on the Windows 11 taskbar (or compact bottom-left dock bar if enabled). |
| `explorer-dedupe.exe --minimized` | **Start minimized:** Launches minimized on the taskbar (or directly as the compact bottom-left bar if enabled). Used by Start with Windows. |
| `explorer-dedupe.exe --tray` | **Optional system tray mode:** Runs silently in the notification area instead of the taskbar. |
| `explorer-dedupe.exe --dedup-now` | **One-shot cleanup:** Scans all currently open File Explorer windows and tabs, focuses one per folder, and safely closes duplicates. |
| `explorer-dedupe.exe --dedup-now --dry-run` | **Safe preview:** Shows which duplicate windows or tabs `--dedup-now` would close without closing anything. |
| `explorer-dedupe.exe --arrange` | **Arrange windows:** Centers 1 Explorer window comfortably, or tiles 2–3 side by side / 4+ in a smart grid. |
| `explorer-dedupe.exe --combine-tabs` | **Combine into tabs:** Merges single-tab Explorer windows into one Windows 11 tabbed window. |
| `explorer-dedupe.exe --list` | **Inspect open windows & tabs:** Lists every open Explorer window/tab's `HWND`, tab count, kind (`fs` / `virtual` / `unknown`), and full folder path. |
| `explorer-dedupe.exe --watch` | **Terminal watch mode:** Runs in the terminal with live log output. Press `Ctrl+C` to stop. |
| `explorer-dedupe.exe --help` | Shows CLI usage and options. |

## Compiling

### Prerequisites

- Windows 11
- [Rust toolchain](https://rustup.rs/) (`rustc` and `cargo`)
- Optional: [Inno Setup 6](https://jrsoftware.org/isinfo.php) to build the Windows Setup installer

### Build Commands

```powershell
# Run unit tests
cargo test

# Build optimized standalone executable -> target\release\explorer-dedupe.exe
cargo build --release

# Build per-user Windows 11 Setup installer -> releases\1.0.0\explorer-dedupe-setup-1.0.0.exe
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" /DMyAppVersion=1.0.0 installer\explorer-dedupe.iss
```

## Core Principles

- Target **Windows 11** using native Windows APIs.
- No Windows system file modifications and no code injection into File Explorer.
- Minimal external dependencies, low CPU and memory footprint.
- **Safety first:** never close an Explorer window or tab displaying a different folder.

## Project Navigation

- [AGENTS.md](AGENTS.md) — Durable instructions, conventions, and folder map for humans and AI agents.
- [CHANGELOG.md](CHANGELOG.md) — Versioned release history.
- [tasks.md](tasks.md) — Current focus, active plan, roadmap, and open technical questions.
- [decisions.md](decisions.md) — Dated architectural, tooling, and workflow decision log.
- [prompts.md](prompts.md) — Reverse-chronological log of program-related user prompts.
- [DESIGN.md](DESIGN.md) — Website design standard (Peter Beens Website Standard) for the GitHub Pages site.
- [research/README.md](research/README.md) — Windows API investigations and architecture comparisons.
- [project-docs/README.md](project-docs/README.md) — Internal project documentation, specs, and testing/release notes.
- [src/README.md](src/README.md) — Rust application source code and module layout.
- [assets/README.md](assets/README.md) — Application icon and live screenshots.
- [installer/README.md](installer/README.md) — Per-user Windows 11 Inno Setup packaging script.
- [releases/README.md](releases/README.md) — Versioned Windows 11 Setup installers, release notes, and SHA-256 checksums.
- [docs/README.md](docs/README.md) — GitHub Pages website (`main` / `/docs`).
