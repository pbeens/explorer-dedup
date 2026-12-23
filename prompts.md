# Prompts — explorer-dedup

Reverse-chronological log of program-related user prompts for `explorer-dedup`.

---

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

## 2026-12-23T00:46:30-05:00 — Define explorer-dedup project scope, requirements, and milestones

- **Goal:** Establish the functional requirements, development principles, agent operating rules, and milestone roadmap for `explorer-dedup`.
- **Summary:** Specified a lightweight Windows 11 native-API background utility that detects duplicate File Explorer windows for the same folder, activates/restores the existing window, and prevents or safely closes the duplicate without Explorer injection or system file changes; defined milestones 0.1–1.0 and prioritized investigating pre-creation interception vs. post-creation resolution before choosing a programming language or framework.
- **Hostname:** `XPS-8950`
- **Technical Context:** Target Windows 11; edge cases include network drives, UNC paths, symlinks, OneDrive, virtual folders, multi-monitor setups, and Windows 11 Explorer tabs.
