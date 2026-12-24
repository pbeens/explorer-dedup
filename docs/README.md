# docs/

Editable GitHub Pages website for `explorer-dedupe` (published directly from `main` / `/docs`).

## What Belongs Here

- Plain semantic HTML (`index.html`), stylesheet (`styles.css` following `../DESIGN.md`), minimal vanilla JS (`theme.js`), `.nojekyll`, and web assets in `assets/`.

## What Does Not Belong Here

- Internal project documentation (belongs in `../project-docs/`).
- Rust application source code (belongs in `../src/`).

## Conventions

- Follow `../DESIGN.md` (Peter Beens Website Standard) for colours, typography, light/dark themes, and layout.
- Any edits pushed to `main` are deployed automatically by GitHub Pages.

## Index

- [index.html](index.html) — Main product landing page for `explorer-dedupe`.
- [styles.css](styles.css) — Design tokens, layout, light/dark themes, and component styles following `../DESIGN.md`.
- [theme.js](theme.js) — Light/dark theme switcher, mobile menu toggle, and SHA-256 copy helper.
- `assets/` — Copied web icons and live screenshots (`explorer-dedupe.{png,ico}`, `screenshot-main.png`, `screenshot-dock-bar.png`).
