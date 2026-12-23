# Tasks — explorer-dedupe

## Current Focus

**Phase:** Milestone 0.4 (+ Auto-Start) Complete — Ready for Tray Verification & Milestone 0.5 (Windows 11 Tabs)

**Goal:** Verify the always-on release tray executable (`target\release\explorer-dedupe.exe`), then investigate and implement Milestone 0.5 (Windows 11 multi-tab support via UI Automation if reliable).

**Proposed Next Steps:**
1. User smoke-test of `target\release\explorer-dedupe.exe` (system tray icon, **Remove duplicate windows now**, **Pause / Resume**, **Start with Windows**, **Exit**).
2. Commit Milestones 0.1–0.4 to Git once verified.
3. Milestone 0.5: Investigate `IUIAutomation` tab inspection, tab selection, and single-tab closing on Windows 11 26H2 while preserving the safety invariant.
4. Milestone 0.6–0.7: Optional config file (e.g., virtual folder policy, navigation dedup toggle), automated test matrix, GitHub Actions CI/Release packaging.
5. Milestone 1.0: Public GitHub release and GitHub Pages site (`site/` -> `docs/` following `DESIGN.md`).

## Roadmap (Upcoming Milestones)

- **0.1** Explorer window enumeration (PoC)
- **0.2** Folder path normalization and comparison
- **0.3** Automatic duplicate detection, foreground activation/restore, and safe close
- **0.4** System tray controls (pause/disable, exit, status)
- **0.5** Windows 11 tab support (if technically feasible)
- **0.6** Configuration and automatic startup with Windows
- **0.7** Automated testing and packaging (standalone `.exe`, optional installer)
- **1.0** Public GitHub release and GitHub Pages site (`site/` -> `docs/`)

## Blocked / Open Questions

- **Deferred to Milestone 0.5:** Verify UI Automation (`IUIAutomation`) reliability across Windows 11 builds for selecting/closing an individual tab inside a multi-tab Explorer window.
- **Deferred to Milestone 0.6:** Decide whether to offer an optional config toggle for deduplicating when manually navigating an existing window into an already-open folder.

## Recently Completed

- Renamed repository internals, crate, assets, and docs to `explorer-dedupe`, created [CHANGELOG.md](CHANGELOG.md) and [releases/README.md](releases/README.md), and packaged version `0.1.0` in `releases/0.1.0/explorer-dedupe.exe`.
- Created custom multi-resolution icon (`assets/explorer-dedupe.ico`, 16–256 px, embedded as Win32 resource ID `1` via `build.rs`), switched default UI to a native Windows 11 taskbar window (`src/window.rs`) with `--minimized` startup support (keeping `--tray` optional), and recompiled release binary (`target\release\explorer-dedupe.exe`, 252 KB; 11/11 unit tests passing).
- Implemented Milestone 0.4 (native Windows 11 system tray host in `src/tray.rs` with `Shell_NotifyIconW`, `TaskbarCreated` recovery, single-instance mutex, and tray menu) and per-user **Start with Windows** toggle (`src/startup.rs`); 11/11 unit tests passing and release binary compiled to 220 KB (`target\release\explorer-dedupe.exe`).
- Implemented and verified Milestone 0.1–0.3 Rust Proof of Concept (`Cargo.toml`, `src/main.rs`, `src/normalize.rs`, `src/dedup.rs`, `src/explorer.rs`); 10/10 unit tests passing and live `--list` / `--dedup-now --dry-run` verified on Windows 11 26H2 (`XPS-8950`).
- Recorded Rust + post-creation event-driven architecture decision in [decisions.md](decisions.md).
- Completed Milestone 0.1 technical investigation ([research/windows-11-explorer-apis.md](research/windows-11-explorer-apis.md)) and language/architecture comparison ([research/architecture-and-language-comparison.md](research/architecture-and-language-comparison.md)), including live read-only `IShellWindows` and toolchain verification on Windows 11 26H2 (`XPS-8950`).
- Initialized agentic project folder structure (`AGENTS.md`, `README.md`, `DESIGN.md`, `tasks.md`, `decisions.md`, `prompts.md`, `research/`, `project-docs/`).
