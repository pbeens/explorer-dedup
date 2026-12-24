# assets/

Visual assets, application icons, and screenshots for `explorer-dedupe`.

## What Belongs Here

- Application icon files (`.ico`) embedded into the Windows executable and installer.
- High-resolution PNG previews of the application icon and live screenshots of the app for documentation and the GitHub Pages site.

## What Does Not Belong Here

- Source code (belongs in `../src/`).
- Website copies of icons and screenshots live in `../docs/assets/` for GitHub Pages.

## Conventions

- Align colours with the Peter Beens Website Standard (`../DESIGN.md`: warm clay accent, charcoal outline `#202124`, warm paper `#fffaf7`) so icons remain legible on both light and dark Windows 11 taskbars.
- Multi-resolution `.ico` files should include 16, 24, 32, 48, 64, and 256 px frames.

## Index

- [explorer-dedupe.ico](explorer-dedupe.ico) — Multi-resolution Windows application and installer icon (16/24/32/48/64/256 px), embedded as resource ID `1` via `build.rs`.
- [explorer-dedupe.png](explorer-dedupe.png) — 256×256 PNG preview of the application icon.
- [screenshot-main.png](screenshot-main.png) — Live screenshot of the `explorer-dedupe v1.0.0` native Windows 11 control window.
- [screenshot-dock-bar.png](screenshot-dock-bar.png) — Live screenshot of the optional always-on-top compact bottom-left dock bar.
