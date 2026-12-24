# releases/

Versioned Windows 11 Setup installers for `explorer-dedupe`.

## What Belongs Here

- Versioned subfolders (`<major>.<minor>.<patch>/`, e.g., `1.0.0/`) containing the compiled per-user Windows 11 setup installer (`explorer-dedupe-setup-<version>.exe`), its `SHA256SUMS.txt` checksum, and `RELEASE-NOTES.md`.

## What Does Not Belong Here

- Raw debug/release Cargo build outputs (those stay in ignored `target/`).
- Installer source scripts (those belong in `../installer/`).
- Source code (`../src/`) or project documentation (`../project-docs/`).

## Generation Workflow

1. Update version in `Cargo.toml` and `installer/explorer-dedupe.iss`, and document changes in `../CHANGELOG.md`.
2. Run `cargo test` and `cargo build --release`.
3. Build the per-user installer with Inno Setup 6:
   ```powershell
   & "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" /DMyAppVersion=<version> installer\explorer-dedupe.iss
   ```
4. Generate `releases\<version>\SHA256SUMS.txt` for `explorer-dedupe-setup-<version>.exe` and write `releases\<version>\RELEASE-NOTES.md`.
5. Update `docs/index.html` with the new version, download link, and SHA-256 checksum, then add the new version to the Index below.

## Index

- [1.0.0](1.0.0/) — Public Windows 11 release (`explorer-dedupe-setup-1.0.0.exe`, [RELEASE-NOTES.md](1.0.0/RELEASE-NOTES.md), SHA-256 checksum).
