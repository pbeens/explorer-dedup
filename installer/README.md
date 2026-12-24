# installer/

Windows installer packaging configuration for `explorer-dedupe`.

## What Belongs Here

- Inno Setup script(s) (`.iss`) used to build the per-user Windows 11 setup executable (`explorer-dedupe-setup-<version>.exe`).

## What Does Not Belong Here

- Compiled binaries or installer outputs (those go in `../releases/<version>/`).
- Application source code (`../src/`) or visual assets (`../assets/`).

## Building the Installer

Prerequisites: [Rust toolchain](https://rustup.rs/) and [Inno Setup 6](https://jrsoftware.org/isinfo.php).

```powershell
cargo test
cargo build --release
& "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" /DMyAppVersion=1.0.0 installer\explorer-dedupe.iss
```

Output is written to `releases\<version>\explorer-dedupe-setup-<version>.exe`.

## Index

- [explorer-dedupe.iss](explorer-dedupe.iss) — Per-user Inno Setup 6 script (installs to `%LOCALAPPDATA%\Programs\explorer-dedupe`, no admin rights required, optional Windows startup task, clean uninstall).
