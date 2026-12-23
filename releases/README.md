# releases/

Versioned, standalone Windows 11 release binaries for `explorer-dedupe`.

## What Belongs Here

- Versioned subfolders (`<major>.<minor>.<patch>/`, e.g., `0.1.0/`) containing the compiled standalone release executable (`explorer-dedupe.exe`) and its `SHA256SUMS.txt` checksum.

## What Does Not Belong Here

- Debug builds or intermediate Cargo build artifacts (those stay in ignored `target/`).
- Source code (`../src/`) or project documentation (`../project-docs/`).

## Generation Workflow

1. Update version in `Cargo.toml` and document changes in `../CHANGELOG.md`.
2. Run `cargo test` and `cargo build --release`.
3. Copy `target\release\explorer-dedupe.exe` into `releases\<version>\explorer-dedupe.exe` and generate `releases\<version>\SHA256SUMS.txt`.
4. Add the new version to the Index below.

## Index

- [0.1.0](0.1.0/) — Initial taskbar-first Windows 11 release (`explorer-dedupe.exe`, SHA-256 checksum).
