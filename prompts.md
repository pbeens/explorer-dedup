# Prompts — explorer-dedupe

Reverse-chronological log of program-related user prompts for `explorer-dedupe`.

---

## 2026-12-23T12:57:02-05:00 — Clean up unneeded and stale files

- **Goal:** Remove stale `explorer-dedup` build artifacts and any unneeded files before renaming the repository folder.
- **Summary:** Requested a complete cleanup of any files that are no longer needed.
- **Hostname:** `XPS-8950`
- **Technical Context:** Audited the full repository tree (confirmed zero stray/orphan source or doc files) and ran `cargo clean` to remove the 745.5 MB `target/` directory containing stale pre-rename `explorer-dedup` binaries and Cargo build cache.

## 2026-12-23T12:52:02-05:00 — Rename project to explorer-dedupe and create v0.1.0 release

- **Goal:** Rename all repository code, assets, and documentation from `explorer-dedup` to `explorer-dedupe`, create `CHANGELOG.md` and `releases/`, and package version `0.1.0`.
- **Summary:** Requested adding an "e" to rename everything in the repository to `explorer-dedupe` (ahead of renaming the folder and GitHub repo), and creating a changelog plus a `releases/` folder with initial release `0.1.0`.
- **Hostname:** `XPS-8950`
- **Technical Context:** Updated `Cargo.toml`, `build.rs`, `src/*`, `assets/explorer-dedupe.{ico,png}`, and all docs; created `CHANGELOG.md`, `releases/README.md`, and `releases/0.1.0/explorer-dedupe.exe` with SHA-256 checksum.

## 2026-12-23T12:38:01-05:00 — Switch default UI from system tray to Windows taskbar window

- **Goal:** Make `explorer-dedupe` live on the Windows 11 taskbar as a lightweight native window (using the custom icon) instead of hiding in the system tray by default.
- **Summary:** Stated preference for the utility to live in the taskbar rather than the system tray.
- **Hostname:** `XPS-8950`
- **Technical Context:** Adding `src/window.rs` with a compact native Win32 control window (status, Remove Duplicate Windows Now, Pause/Resume, Start with Windows, Exit) as the default mode, starting minimized on Windows login (`--minimized`), while keeping `--tray` available as an optional CLI flag.

## 2026-12-23T12:37:14-05:00 — Create custom application icon and recompile

- **Goal:** Design a custom multi-resolution Windows icon for `explorer-dedupe`, embed it in the executable and system tray, and recompile the release binary.
- **Summary:** Requested creating a suitable icon for `explorer-dedupe` and recompiling the application.
- **Hostname:** `XPS-8950`
- **Technical Context:** Generating a multi-size `.ico` (16/24/32/48/64/256px) in `assets/explorer-dedupe.ico`, embedding as Win32 icon resource ID `1` via `build.rs` (`winresource`), and loading it in `src/tray.rs`.

## 2026-12-23T01:12:00-05:00 — Implement system tray host and Start with Windows toggle

- **Goal:** Build Milestone 0.4 (silent Windows 11 system tray app with Pause/Resume, Remove duplicate windows now, and Exit) plus single-instance guard and Milestone 0.6 Start-with-Windows registry toggle.
- **Summary:** Approved proceeding with implementing the always-on background system tray utility and Windows startup integration.
- **Hostname:** `XPS-8950`
- **Technical Context:** Native Win32 `Shell_NotifyIconW`, `TaskbarCreated` recovery, `CreateMutexW` single-instance guard, `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` toggle, and `windows_subsystem = "windows"` on release builds.

## 2026-12-23T01:11:00-05:00 — Ask how to run explorer-dedupe live all the time

- **Goal:** Plan always-on background execution (system tray host and automatic startup with Windows).
- **Summary:** Confirmed that deduplication works and asked how to keep `explorer-dedupe` running live all the time on Windows 11.
- **Hostname:** `XPS-8950`
- **Technical Context:** Connects Milestone 0.4 (silent `Shell_NotifyIconW` system tray host + single-instance mutex) with Milestone 0.6 (`HKCU\...\Run` auto-start toggle).

## 2026-12-23T01:08:18-05:00 — Document build/run options in README and explain duplicate-window behavior

- **Goal:** Add compile and CLI usage instructions to `README.md` and address why two already-open duplicate Explorer windows were not automatically closed.
- **Summary:** Requested adding instructions for compiling and running the various CLI modes to `README.md`, and reported having two open Explorer windows showing the same folder with no automatic action occurring.
- **Hostname:** `XPS-8950`
- **Technical Context:** Clarified `--watch` (new windows only) vs. `--dedup-now` (existing duplicates), and hardened `--watch` with an `EVENT_SYSTEM_FOREGROUND` hook in `src/explorer.rs`.

## 2026-12-23T01:00:52-05:00 — Approve Rust stack, automatic new-window dedup, and manual cleanup menu item

- **Goal:** Finalize architecture/language selection and begin building the Milestone 0.1–0.3 Proof of Concept.
- **Summary:** Selected Rust for the implementation, confirmed automatic deduplication when new File Explorer windows open, and requested a menu option to manually remove existing duplicate windows.
- **Hostname:** `XPS-8950`
- **Technical Context:** Proceeding with Rust + `windows` (`windows-rs`) crate; adding on-demand duplicate cleanup alongside automatic new-window monitoring.

## 2026-12-23T00:54:49-05:00 — Execute Milestone 0.1 technical investigation

- **Goal:** Complete the Milestone 0.1 Windows 11 API research and language/architecture comparison before committing to a toolchain.
- **Summary:** Directed the agent to proceed with the planned Milestone 0.1 research phase, resulting in API investigation notes, live read-only Windows 11 `IShellWindows` verification, local toolchain checks, and a language/architecture recommendation.
- **Hostname:** `XPS-8950`
- **Technical Context:** Verified on Windows 11 Build 26300 (26H2) with `rustc 1.99.1`, `.NET SDK 8.0.424`, and Visual Studio Community 2022 installed.

## 2026-12-23T00:51:16-05:00 — Approve initial project structure

- **Goal:** Create the approved agentic folder structure and starter project files.
- **Summary:** Approved generating the proposed lean repository structure, root instruction and tracking files, copied `DESIGN.md`, and initial `research/` and `project-docs/` folders.
- **Hostname:** `XPS-8950`

## 2026-12-23T00:50:15-05:00 — Confirm website tech, DESIGN.md placement, and deferred folders

- **Goal:** Finalize website implementation approach and repository setup scope.
- **Summary:** Specified keeping the companion website lightweight without Quarto for now (revisiting Quarto only if it grows to many pages), requested copying `DESIGN.md` into the repo root, deferred `scripts/` and `skills/` until repeatable needs emerge, and asked what technology will be used for the project.
- **Hostname:** `XPS-8950`
- **Technical Context:** Website planned as plain HTML/CSS/JS authored in `site/` and published to `docs/`; utility language/framework remains deferred until Milestone 0.1 Windows API research completes.

## 2026-12-23T00:49:05-05:00 — Specify GitHub Pages publishing and website design standard

- **Goal:** Establish website hosting and design constraints.
- **Summary:** Directed that the project will publish a website via GitHub Pages using `docs/` and follow the Peter Beens Website Standard from `D:\GitHub\create-alt-text-using-strata\DESIGN.md`.
- **Hostname:** `XPS-8950`

## 2026-12-23T00:46:30-05:00 — Define explorer-dedupe project scope, requirements, and milestones

- **Goal:** Establish the functional requirements, development principles, agent operating rules, and milestone roadmap for `explorer-dedupe`.
- **Summary:** Specified a lightweight Windows 11 native-API background utility that detects duplicate File Explorer windows for the same folder, activates/restores the existing window, and prevents or safely closes the duplicate without Explorer injection or system file changes; defined milestones 0.1–1.0 and prioritized investigating pre-creation interception vs. post-creation resolution before choosing a programming language or framework.
- **Hostname:** `XPS-8950`
- **Technical Context:** Target Windows 11; edge cases include network drives, UNC paths, symlinks, OneDrive, virtual folders, multi-monitor setups, and Windows 11 Explorer tabs.
