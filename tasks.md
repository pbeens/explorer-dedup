# Tasks — explorer-dedup

## Current Focus

**Phase:** Milestone 0.1 — Technical Investigation & Architecture Comparison

**Goal:** Determine the most reliable, lightweight native Windows 11 approach for detecting and resolving duplicate File Explorer windows before committing to a programming language or framework.

**Proposed Next Steps:**
1. Research Windows APIs for enumerating File Explorer windows and extracting normalized folder paths (including special/virtual folders, UNC/network paths, symlinks, and OneDrive).
2. Investigate the primary architectural question: can duplicate folder openings be intercepted *before* Explorer creates a new window (without code injection or system file changes), or must duplicates be detected and resolved immediately *after* creation?
3. Investigate Windows 11 File Explorer tab APIs/feasibility (e.g., UI Automation, ShellWindows behavior with tabs) and document concrete limits.
4. Compare candidate languages/toolchains (e.g., C++ Win32/COM, Rust `windows-rs`, C# .NET Native AOT) on binary size, memory usage, API ergonomics, tray UI, and packaging.
5. Summarize findings in `research/`, record architectural choices in `decisions.md`, and request user approval before starting the Milestone 0.1 PoC.

**Success Criteria:**
- Written comparison in `research/` answering interception vs. post-creation detection with verified Windows 11 API references.
- Clear recommendation for language/framework with trade-offs and revisit conditions.
- User approval obtained before creating `src/` and writing PoC code.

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

- Can duplicate Explorer windows be intercepted pre-creation without Explorer injection or system file modification, or is fast post-creation detection/resolution the only compliant path?
- Which language/framework best balances minimal footprint, native COM/Win32 ergonomics, and clean packaging?
- To what extent can Windows 11 File Explorer tabs be inspected and activated reliably via public Windows APIs?
- How should virtual folders (e.g., This PC, Quick Access, Control Panel, Recycle Bin) and OneDrive/UNC/symlink paths be normalized and compared?

## Recently Completed

- Initialized agentic project folder structure (`AGENTS.md`, `README.md`, `DESIGN.md`, `tasks.md`, `decisions.md`, `prompts.md`, `research/`, `project-docs/`).
