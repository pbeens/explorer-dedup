# Tasks — explorer-dedupe

## Current Focus

**Phase:** **v1.0.0 Release Ready**

**Goal:** Commit and push `v1.0.0`, publish the GitHub Release (`releases/1.0.0/explorer-dedupe-setup-1.0.0.exe`, `SHA256SUMS.txt`, `RELEASE-NOTES.md`), and enable GitHub Pages (`main` / `/docs`).

**Proposed Next Steps:**
1. Commit all `v1.0.0` changes and push to `main`.
2. Tag `v1.0.0` and create the GitHub Release using [releases/1.0.0/RELEASE-NOTES.md](releases/1.0.0/RELEASE-NOTES.md).
3. Enable GitHub Pages from `main` / `/docs` in repository Settings.
4. Post-1.0 ideas (`1.1+`): optional config file (e.g., virtual folder policy), automated GitHub Actions release builds, and code signing.

## Roadmap

- **0.1–0.4** *(Done)* Core COM enumeration, path normalization, automatic duplicate detection, taskbar & tray UI, startup integration.
- **0.5** *(Done)* Windows 11 multi-tab support via UI Automation (tab switching + verified single-tab closing + automatic tab watching).
- **1.0.0** *(Done)* Arrange Side by Side (progressive centered sizing), Combine into Tabs, Search Open Folders, always-on-top compact bottom-left dock bar, per-user Inno Setup installer, and GitHub Pages site (`site/` -> `docs/`).
- **1.1+** *(Future)* Optional configuration file, GitHub Actions CI/Release automation, and code signing.

## Recently Completed

- Cut **v1.0.0** release: built [releases/1.0.0/explorer-dedupe-setup-1.0.0.exe](releases/1.0.0/explorer-dedupe-setup-1.0.0.exe) (16/16 unit tests passing), captured live `v1.0.0` screenshots (`assets/screenshot-main.png`, `assets/screenshot-dock-bar.png`), updated the GitHub Pages site (`site/` -> `docs/`), updated `CHANGELOG.md`, `README.md`, and `releases/`, removed obsolete pre-release folders and `target/` build cache.
- Added automatic tab-level duplicate watching in `WatchSession` (`src/explorer.rs`) and verified live on Windows 11 26H2.
- Added **Always-on-top compact bar (bottom-left; hover or click)** mode (`src/window.rs`, `src/startup.rs`) and refined **Arrange Side by Side** progressive centered sizing (`src/layout.rs`).
- Implemented Milestone 0.5 tab-aware deduplication and tab switching (`src/uia_tabs.rs`, `src/dedup.rs`, `src/explorer.rs`, `src/window.rs`).
- Added **Arrange Side by Side**, **Combine into Tabs**, **Search Open Folders**, and versioned title bar.
- Created per-user Inno Setup 6 installer (`installer/explorer-dedupe.iss`) and GitHub Pages site (`site/` -> `docs/` following `DESIGN.md`).
