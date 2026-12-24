# Decisions — explorer-dedupe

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

## 2026-12-24 — Simplify Plain HTML GitHub Pages Site to Edit Directly in `docs/`

- **Decision:** Keep the plain HTML/CSS/JS GitHub Pages website directly in `docs/` (with web assets in `docs/assets/`) and remove the separate `site/` folder and `scripts/publish-site.ps1` sync script.
- **Context:** Because the site is a small single-page plain HTML/CSS/JS site (not built by Quarto or another static-site generator), maintaining a separate `site/` directory and manually running `publish-site.ps1` before every push added unnecessary friction with no build benefit.
- **Alternatives Considered:** Keeping `site/` + `scripts/publish-site.ps1`; adding a GitHub Actions workflow to copy `site/` into Pages on push.
- **Revisit Conditions:** Re-introduce a separate source directory if the site ever migrates to Quarto or another static-site generator that compiles/wipes `docs/`.

## 2026-12-23 — Ship Releases as a Single Per-User Windows Setup Installer (Inno Setup)

- **Decision:** Package and distribute `explorer-dedupe` releases as a single per-user Windows 11 Setup installer (`releases/<version>/explorer-dedupe-setup-<version>.exe` built from `installer/explorer-dedupe.iss` with Inno Setup 6), rather than offering both a setup installer and a separate portable `.exe`.
- **Context:** A single Setup download eliminates user confusion ("portable vs. installer") and prevents breaking the **Start automatically with Windows** registry path when users run a portable `.exe` from `Downloads`. Installing per-user (`PrivilegesRequired=lowest`) into `%LOCALAPPDATA%\Programs\explorer-dedupe` requires no admin rights while providing Start Menu shortcuts and a clean uninstaller that removes the startup registry entry.
- **Alternatives Considered:** Shipping only a portable `.exe`; shipping both a portable `.exe` and a Setup installer side-by-side.
- **Revisit Conditions:** Revisit and add a standalone portable `.exe` release asset if users specifically request a zero-install or USB-portable distribution alongside the installer.

## 2026-12-23 — Rename Project to `explorer-dedupe` and Track Versions in `CHANGELOG.md` + `releases/`

- **Decision:** Rename the project, crate, binary, window/mutex/registry identifiers, and assets to `explorer-dedupe`, maintain version history in root `CHANGELOG.md` (Keep a Changelog / SemVer), and store versioned standalone release binaries in `releases/<version>/` starting with `0.1.0`.
- **Context:** User prefers the spelling `explorer-dedupe` (and will rename the GitHub repository and local folder to match) and wants structured versioned releases starting at `0.1.0`.
- **Alternatives Considered:** Keeping `explorer-dedup`; publishing binaries only via GitHub Releases without a local `releases/` folder.
- **Revisit Conditions:** Revisit storing binaries directly in Git under `releases/` if binary sizes grow significantly or if automated GitHub Releases fully replace local release snapshots.

## 2026-12-23 — Use Rust (`windows-rs`) and Event-Driven Post-Creation Resolution

- **Decision:** Build `explorer-dedupe` in **Rust** using Microsoft's official `windows` (`windows-rs`) crate, using an out-of-process, event-driven **post-creation detection & resolution** architecture. Deduplicate automatically when new File Explorer windows open, and also provide an on-demand "Remove duplicate windows" action (CLI in PoC, system tray menu item in Milestone 0.4).
- **Context:** The Milestone 0.1 investigation (`research/windows-11-explorer-apis.md` and `research/architecture-and-language-comparison.md`) confirmed that universal pre-creation interception is not achievable without Explorer DLL injection or fragile registry overrides. Rust (`rustc 1.99.1` already installed locally) delivers a small single-file `.exe`, minimal RAM footprint, RAII safety for COM/Win32 handles and `AttachThreadInput`, and built-in `cargo test`.
- **Alternatives Considered:** C++20 (MSVC + WIL) — runner-up with slightly smaller binary but heavier build/test wiring; C#/.NET 8 — higher runtime/memory overhead or Native AOT COM interop friction; registry verb hijacking — misses `Win+E`, taskbar, and `SHOpenFolderAndSelectItems`.
- **Revisit Conditions:** Revisit if a required Windows 11 Shell/UIA COM API proves impractical in `windows-rs`, or if users request automatic deduplication during in-window navigation (planned as an optional setting in Milestone 0.6).

## 2026-12-23 — Defer Language and Framework Selection Until After API Investigation *(Superseded)*

- **Decision:** *(Superseded by the Rust / `windows-rs` decision above.)* Do not commit to a programming language, runtime, or GUI/tray framework until the Milestone 0.1 Windows API and architecture investigation is completed.
- **Context:** The utility must run unobtrusively on Windows 11 with native APIs, minimal dependencies, no Explorer code injection, and low CPU/memory overhead. API ergonomics (COM `IShellWindows`, `SetWinEventHook`, UI Automation) and packaging constraints should drive the language choice rather than guessing up front.
- **Alternatives Considered:** Picking C++, Rust, or C#/.NET immediately during project initialization.
- **Revisit Conditions:** Revisit and supersede with a concrete language decision once `research/` documents the API findings and trade-offs.

## 2026-12-23 — Plain HTML/CSS/JS Website Published to `docs/` Following `DESIGN.md`

- **Decision:** Publish the project website via GitHub Pages from `docs/` using plain semantic HTML, CSS, and minimal vanilla JS (authored in `site/` once website work begins), governed by the Peter Beens Website Standard copied into root `DESIGN.md`.
- **Context:** The project site is expected to be small, so a full static-site generator like Quarto adds unnecessary tooling overhead right now. Keeping editable sources separate from generated `docs/` preserves a clean publishing boundary.
- **Alternatives Considered:** Using Quarto or another static-site generator from day one; hosting documentation only as repository Markdown without a website.
- **Revisit Conditions:** Migrate to Quarto (or another static-site generator) if the site grows to numerous pages where shared layouts, navigation, or content tooling become cumbersome to maintain in plain HTML.
