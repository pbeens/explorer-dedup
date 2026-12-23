# Decisions — explorer-dedup

Curated, dated record of consequential architectural, tooling, and workflow decisions.

> Current code, configuration, and newer explicit instructions take precedence if an entry becomes stale.

## Entry Template

```markdown
## YYYY-MM-DD — Short Decision Title

- **Decision:** What was chosen.
- **Context:** The problem or requirement driving this choice.
- **Alternatives Considered:** Other viable options evaluated.
- **Revisit Conditions:** What would justify changing this decision.
```

---

## 2026-12-23 — Defer Language and Framework Selection Until After API Investigation

- **Decision:** Do not commit to a programming language, runtime, or GUI/tray framework until the Milestone 0.1 Windows API and architecture investigation is completed.
- **Context:** The utility must run unobtrusively on Windows 11 with native APIs, minimal dependencies, no Explorer code injection, and low CPU/memory overhead. API ergonomics (COM `IShellWindows`, `SetWinEventHook`, UI Automation) and packaging constraints should drive the language choice rather than guessing up front.
- **Alternatives Considered:** Picking C++, Rust, or C#/.NET immediately during project initialization.
- **Revisit Conditions:** Revisit and supersede with a concrete language decision once `research/` documents the API findings and trade-offs.

## 2026-12-23 — Plain HTML/CSS/JS Website Published to `docs/` Following `DESIGN.md`

- **Decision:** Publish the project website via GitHub Pages from `docs/` using plain semantic HTML, CSS, and minimal vanilla JS (authored in `site/` once website work begins), governed by the Peter Beens Website Standard copied into root `DESIGN.md`.
- **Context:** The project site is expected to be small, so a full static-site generator like Quarto adds unnecessary tooling overhead right now. Keeping editable sources separate from generated `docs/` preserves a clean publishing boundary.
- **Alternatives Considered:** Using Quarto or another static-site generator from day one; hosting documentation only as repository Markdown without a website.
- **Revisit Conditions:** Migrate to Quarto (or another static-site generator) if the site grows to numerous pages where shared layouts, navigation, or content tooling become cumbersome to maintain in plain HTML.
