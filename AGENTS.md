# AGENTS.md — explorer-dedupe

## Purpose

`explorer-dedupe` is a lightweight Windows 11 background utility that prevents multiple File Explorer windows from displaying the same folder. When a duplicate folder window is opened, the utility activates the existing window (restoring it if minimized) and prevents or safely closes the redundant window.

## Scope & Core Principles

- Target **Windows 11** initially.
- Use **native Windows APIs** wherever practical; minimize external dependencies.
- **Never** modify Windows system files or inject code into File Explorer.
- **Safety invariant:** Never close an Explorer window displaying a different folder.
- Do not commit to a programming language or framework until the initial technical investigation in `research/` is complete and recorded in `decisions.md`.
- Identify technical limitations honestly rather than assuming functionality is achievable.
- Do not introduce unnecessary features, abstractions, or dependencies.

## Expected Deliverables

1. Technical investigation of Windows APIs, interception vs. post-creation resolution, Windows 11 tabs, and language/framework trade-offs.
2. Working proof of concept (window enumeration, path normalization, duplicate detection, activation, safe close).
3. Lightweight background utility with optional system tray controls, configuration, and startup with Windows.
4. Reproducible tests covering duplicates, minimized windows, navigation, tabs, special/virtual folders, network/UNC paths, symlinks, OneDrive, and multi-monitor setups.
5. Standalone executable, optional Windows installer, and automated GitHub Releases.
6. Technical documentation and a small GitHub Pages website following `DESIGN.md`.

## Folder Map

- `README.md` — Project overview and entrypoint.
- `AGENTS.md` — Durable instructions and conventions (this file).
- `CHANGELOG.md` — Versioned release history (Keep a Changelog / SemVer).
- `DESIGN.md` — Website design standard (Peter Beens Website Standard) for the GitHub Pages site.
- `tasks.md` — Active tasks, current plan, open questions, and recent handoff notes.
- `decisions.md` — Dated rationale for consequential architectural, tooling, and workflow decisions.
- `prompts.md` — Reverse-chronological log of program-related user prompts.
- `research/` — Technical investigations, API notes, and architecture comparisons (indexed by `research/README.md`).
- `project-docs/` — Internal project documentation, specs, and testing/release notes (indexed by `project-docs/README.md`).
- `src/` — Rust application source code (indexed by `src/README.md`).
- `assets/` — Application icons and visual assets (indexed by `assets/README.md`).
- `installer/` — Per-user Windows 11 Inno Setup packaging script (indexed by `installer/README.md`).
- `releases/` — Versioned Windows 11 Setup installers and checksums (indexed by `releases/README.md`).
- `docs/` — Editable GitHub Pages website source and output (indexed by `docs/README.md`, served directly from `main` / `/docs`).

### Deferred Folders (Create Only When Needed)

- `tests/` — Integration test suites (unit tests currently live alongside `src/`).
- `scripts/` — Shared project utilities (build, test, packaging) not tied to a single skill.
- `skills/` — Reusable project-specific agent workflows (`SKILL.md`).
- `build/` or `dist/` — Compiled binaries, packaged executables, and installers.

## Rules for Agents

### Durable vs. Changing Files

- Keep `AGENTS.md` concise and durable. Do **not** turn it into a session log, task list, or changelog.
- Read `AGENTS.md` first, then `tasks.md` when active work is being tracked, and consult `decisions.md` before making consequential changes.
- Store active plans, milestones, open questions, and changing tasks in `tasks.md`. Do not embed detailed task lists inline inside core deliverables.
- Record consequential architectural, workflow, tooling, or organizational decisions in `decisions.md` (date, decision, context, alternatives considered, revisit conditions). If an entry conflicts with current code, configuration, or newer explicit instructions, treat current code/instructions as the source of truth and update the log.
- Record every program-related user prompt in root-level `prompts.md` in strict reverse chronological order (newest at top) with: local ISO-like timestamp, short goal line, paraphrased prompt summary, active computer hostname, and optional technical-context line. Do not log unrelated administrative/meta prompts or secrets.

### Planning, Approval & Safety

- Establish measurable acceptance criteria in `tasks.md` before implementing non-trivial features.
- Before non-trivial implementation work, write or update a concise plan in `tasks.md` (goal, proposed steps, assumptions, open questions/risks, success criteria).
- Ask for user approval before substantial, risky, or structurally significant changes, or when a consequential architectural/product decision cannot be resolved through research and testing.
- Test changes before committing them. Make incremental, focused Git commits.
- Keep planning proportional to the work, and update `tasks.md` after implementation and verification.

### Website & Design Rules

- Before changing any website UI, read `DESIGN.md` (and `DESIGN.local.md` if present).
- Edit the plain HTML/CSS/JS GitHub Pages site directly in `docs/`. (Only re-introduce a separate source folder if the site migrates to a static-site generator like Quarto.)

### Organization, Naming & Documentation

- Use lowercase `kebab-case` for folder names unless explicitly instructed otherwise.
- Every organizational folder (input, source, docs, workflows, or output) must have a concise `README.md` explaining what belongs there, what does not, and any conventions. For build-managed folders that are wiped/recreated (like `docs/`), have the build generate its `README.md` if needed.
- **No orphan docs:** Whenever you create or update a document, add or update links in the nearest relevant `README.md` in the same change. Update the `AGENTS.md` folder map whenever top-level structure changes.
- Ask the user before making major structural changes to the repository.

### Skill Opportunity Detection

- Watch for recurring multi-step workflows (e.g., running a multi-case Explorer verification matrix, packaging a Windows release, or building/verifying the GitHub Pages site). When a pattern repeats and would benefit from a standardized procedure, propose creating a focused skill under `skills/<skill-name>/SKILL.md` rather than creating one speculatively.

> [!NOTE]
> This project was initialized using the agentic master prompt provided by [AgenticProjectInitializer](https://github.com/pbeens/AgenticProjectInitializer/blob/main/master-prompt.md).
