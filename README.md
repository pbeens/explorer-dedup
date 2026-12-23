# explorer-dedup

A lightweight Windows 11 background utility that prevents multiple File Explorer windows from displaying the same folder.

When you open a folder that is already displayed in an existing File Explorer window, `explorer-dedup` activates that window (restoring it if minimized) and prevents or safely closes the redundant window.

## Status

**Current phase:** Milestone 0.1 — Technical Investigation & Architecture Comparison.

No programming language or framework has been committed yet; the initial investigation will evaluate native Windows APIs and implementation trade-offs before starting the proof of concept.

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
- [tasks.md](tasks.md) — Current focus, active plan, roadmap, and open technical questions.
- [decisions.md](decisions.md) — Dated architectural, tooling, and workflow decision log.
- [prompts.md](prompts.md) — Reverse-chronological log of program-related user prompts.
- [DESIGN.md](DESIGN.md) — Website design standard (Peter Beens Website Standard) for the GitHub Pages site.
- [research/README.md](research/README.md) — Windows API investigations and architecture comparisons.
- [project-docs/README.md](project-docs/README.md) — Internal project documentation, specs, and testing/release notes.
