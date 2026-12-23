# explorer-dedup

A lightweight Windows 11 background utility that prevents multiple File Explorer windows from displaying the same folder.

When you open a folder that is already displayed in an existing File Explorer window, `explorer-dedup` activates that window (restoring it if minimized) and prevents or safely closes the redundant window.

## Status

**Current phase:** Milestone 0.4 + Startup Complete (Rust + `windows-rs`).

`explorer-dedup` compiles to a standalone ~252 KB native Windows 11 executable with a custom multi-resolution folder icon. By default it lives on the Windows 11 taskbar as a compact native window (and can be minimized to the taskbar or optionally run in `--tray` mode), with automatic deduplication, **Remove Duplicate Windows Now**, **Pause / Resume**, and **Start automatically with Windows (minimized)**. Windows 11 multi-tab support (Milestone 0.5) is up next.

## Compiling

### Prerequisites

- Windows 11
- [Rust toolchain](https://rustup.rs/) (`rustc` and `cargo`)

### Build Commands

- **Debug build** (fast compile, for local testing):
  ```powershell
  cargo build
  ```
  Output: `target\debug\explorer-dedup.exe`

- **Release build** (optimized, stripped standalone `.exe`):
  ```powershell
  cargo build --release
  ```
  Output: `target\release\explorer-dedup.exe`

- **Run unit tests:**
  ```powershell
  cargo test
  ```

## Running

### Always-On Taskbar Mode (Default & Recommended)

1. Build the release executable:
   ```powershell
   cargo build --release
   ```
2. Launch `target\release\explorer-dedup.exe` (or copy it to a permanent folder like `%LOCALAPPDATA%\explorer-dedup\` and launch it from there).
3. It opens a compact native Windows 11 window living right on the **taskbar** (with our custom overlapping-folders icon, which you can also pin to the taskbar). Minimize the window to keep it running quietly on the taskbar. Controls inside the window:
   - **Status** (`Active` or `Paused`) and last action feedback
   - **Remove Duplicate Windows Now** — cleans up any currently open duplicate single-tab Explorer windows
   - **Pause Watching / Resume Watching**
   - **Start automatically with Windows (minimized)** — adds/removes a per-user `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` entry launching `explorer-dedup.exe --minimized` (no admin rights needed)
   - **Exit** (or close the window)

> **Tip:** Copy `explorer-dedup.exe` to its permanent folder *before* checking **Start automatically with Windows**, since the startup entry points to the current executable path. A built-in single-instance guard prevents launching multiple copies and brings the existing window to the front if launched again.

### Command-Line Options

You can run via `cargo run -- [OPTIONS]` during development, or invoke `explorer-dedup.exe [OPTIONS]` from PowerShell/CMD:

| Command | What It Does |
| --- | --- |
| `explorer-dedup.exe` | **Taskbar window mode (default):** Runs as a lightweight native window on the Windows 11 taskbar. |
| `explorer-dedup.exe --minimized` | **Start minimized on the taskbar:** Launches directly minimized on the taskbar (used by Start with Windows). |
| `explorer-dedup.exe --tray` | **Optional system tray mode:** Runs silently in the notification area instead of the taskbar. |
| `explorer-dedup.exe --watch` | **Terminal watch mode:** Runs in the terminal with live log output and deduplicates newly opened duplicate Explorer windows. Press `Ctrl+C` to stop. |
| `explorer-dedup.exe --dedup-now` | **One-shot cleanup:** Scans all **currently open** File Explorer windows, activates the kept window for each duplicate folder, and closes single-tab duplicates immediately. |
| `explorer-dedup.exe --dedup-now --dry-run` | **Safe preview:** Shows which currently open duplicate windows `--dedup-now` would keep and close, without closing anything. |
| `explorer-dedup.exe --list` | **Inspect open windows:** Lists every open File Explorer window's `HWND`, tab count, kind (`fs` / `virtual` / `unknown`), and resolved folder path. |
| `explorer-dedup.exe --help` | Shows CLI usage and options. |

> **Note:** Automatic watch mode leaves duplicates that were already open before startup untouched—use **Remove Duplicate Windows Now** or `--dedup-now` to clean up existing duplicates. Multi-tab Explorer windows (`TABS > 1`) are always skipped for safety until Milestone 0.5.

## Core Principles

- Target **Windows 11** initially using native Windows APIs.
- No Windows system file modifications and no code injection into File Explorer.
- Minimal external dependencies, low CPU and memory footprint.
- **Safety first:** never close an Explorer window displaying a different folder.

## Planned Milestones

| Milestone | Deliverable |
| --- | --- |
| 0.1 | Explorer window enumeration (research + PoC) |
| 0.2 | Folder path normalization and comparison |
| 0.3 | Automatic duplicate detection and resolution |
| 0.4 | System tray controls |
| 0.5 | Windows 11 tab support, if technically feasible |
| 0.6 | Configuration and automatic startup |
| 0.7 | Automated testing and packaging |
| 1.0 | Public GitHub release and GitHub Pages site |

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
- [assets/README.md](assets/README.md) — Application icon and visual assets.
- [releases/README.md](releases/README.md) — Versioned standalone Windows 11 release executables.
