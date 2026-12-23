# Architecture & Language / Framework Comparison

*Date:* 2026-12-23  
*Local environment verified on `XPS-8950` (Windows 11 Build 26300 / 26H2):*
- `rustc 1.99.1` / `cargo 1.99.1` (on PATH)
- `.NET SDK 8.0.424` (on PATH)
- `Visual Studio Community 2022` (installed; MSVC available via Developer Prompt / `vswhere`)

This document compares candidate languages and toolchains for `explorer-dedupe` against the project's core requirements: Windows 11 native APIs, minimal dependencies, low CPU/memory footprint, reliability, automated testing, and clean standalone `.exe` / installer packaging.

---

## Candidate Comparison

| Criterion | Rust (`windows` / `windows-rs`) | C++20 (Win32 / COM / WIL, MSVC) | C# / .NET 8 (Win32 / WinForms / Native AOT) |
| --- | --- | --- | --- |
| **Native Win32 & COM support** | Excellent — official Microsoft-maintained `windows` crate covers Win32, Shell COM (`IShellWindows`, `IShellBrowser`, `IShellItem`), `SetWinEventHook`, UIA, and `Shell_NotifyIconW`. | Best-in-class — direct SDK headers, WIL/ATL smart pointers, zero translation layer. | Mixed — great with classic COM interop on full .NET, but built-in COM (`IDispatch` / `SHDocVw`) is disabled in Native AOT and requires manual `ComWrappers` or CsWin32. |
| **Binary size (standalone `.exe`)** | ~0.5–2 MB (single static `.exe`, no runtime needed). | ~0.15–0.5 MB (single `.exe` with static CRT). | ~60–80 MB (self-contained runtime) or ~5–15 MB (Native AOT, with COM limitations) or requires .NET 8 Desktop Runtime installed. |
| **Idle memory footprint** | ~2–5 MB private working set. | ~1–3 MB private working set. | ~25–45 MB (full .NET + WinForms). |
| **Memory & thread safety** | Strong compile-time safety; `unsafe` isolated to thin Win32/COM FFI wrappers; RAII drop guards prevent leaked `AttachThreadInput` / COM handles. | Manual discipline required (easy to leak PIDLs, COM refs, or mishandle `AttachThreadInput` without WIL). | Memory-safe GC, but COM RCW lifetimes (`Marshal.ReleaseComObject`) can leak Explorer handles if mishandled. |
| **System tray & config** | Native `Shell_NotifyIconW` + hidden message-only window (`HWND_MESSAGE`) + simple TOML/JSON config (`serde`) or zero-dep INI. | Native `Shell_NotifyIconW` + hidden window; config requires adding a third-party library or Win32 INI. | Very fast to build tray UI with WinForms `NotifyIcon`, at the cost of WinForms/CLR overhead. |
| **Unit & integration testing** | Built-in `cargo test` for path normalization, deduplication state machine, and Windows integration tests. | Requires adding a test framework (GoogleTest / Catch2) + CMake/MSBuild wiring. | Built-in `dotnet test` (xUnit/NUnit). |
| **Build & GitHub Actions CI** | Trivial (`cargo build --release`, `cargo test`); reproducible `Cargo.lock`; already on PATH locally. | Moderate (CMake + MSVC toolset + vcpkg if any deps are used). | Easy (`dotnet publish`), though AOT + COM interop adds friction. |

---

## Architectural Design (Language-Agnostic Core)

Regardless of language, the utility should be split into small, testable layers:

1. **Shell & Window Adapter (Win32/COM):**
   - Enumerates `CabinetWClass` entries via `IShellWindows` and extracts `{ hwnd, tab_hwnd, tab_count_in_hwnd, folder_identity }`.
   - Listens for shell window events (`DShellWindowsEvents` + optional `SetWinEventHook`) on a dedicated STA (Single-Threaded Apartment) message loop—required for Shell COM and `Shell_NotifyIconW`.
2. **Path & Identity Normalizer (Pure + OS-assisted):**
   - Normalizes filesystem paths, resolves symlinks/mapped drives safely without hydrating OneDrive placeholders, and normalizes virtual folder parsing names / PIDLs.
   - Fully unit-testable in isolation.
3. **Deduplication Policy & Safety Engine (Pure logic):**
   - Given the current snapshot of Explorer windows and a newly registered window/tab:
     - Never matches `Unknown` identities.
     - Picks the canonical existing window to keep (oldest / previously active).
     - Enforces the safety invariant: **only authorizes `WM_CLOSE` if `tab_count == 1`** (until Milestone 0.5 adds verified single-tab UIA closing).
     - Debounces rapid duplicate events (e.g., multiple `WindowRegistered` / `NavigateComplete2` notifications).
4. **Window Controller (Win32):**
   - Restores minimized windows (`IsIconic` + `ShowWindow(SW_RESTORE)`), activates foreground safely (RAII `AttachThreadInput` guard), and posts `WM_CLOSE` to the verified duplicate `HWND`.
5. **Tray & Lifecycle Host (Milestone 0.4+):**
   - Runs on the same lightweight STA message loop using `Shell_NotifyIconW` (Enable/Pause toggle, status, Startup with Windows via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, Exit).

---

## Recommendation

**Recommended stack: Rust with Microsoft's official `windows` (`windows-rs`) crate.**

### Why Rust Wins for `explorer-dedupe`

- **Matches every project principle:** Truly lightweight (~1–2 MB standalone `.exe`, ~2–5 MB RAM, zero external runtime dependencies), 100% native Win32/COM via Microsoft's own `windows` crate, no Explorer injection.
- **Safety for a 24/7 background utility:** RAII drop guards guarantee `CoTaskMemFree` (PIDLs), `AttachThreadInput(..., FALSE)`, and `UnhookWinEvent` always clean up—even on error paths.
- **Fastest clean path to tested releases:** `rustc 1.99.1` and `cargo` are already installed on this machine, `cargo test` gives us immediate unit/integration tests for Milestone 0.2/0.7, and GitHub Actions can compile and publish release binaries cleanly.
- **Runner-up:** C++20 (MSVC + WIL) is also completely viable if you prefer zero non-Microsoft crates and the absolute smallest binary (<500 KB), at the cost of more manual build/test setup.

### Open Product Question Before Implementation

- **Navigation into an existing folder:** Should `explorer-dedupe` deduplicate *only* when a **new** Explorer window is opened showing an already-open folder, or *also* when you manually navigate an existing Explorer window into a folder that is already open in another window?
  - *Default recommendation:* Deduplicate **newly opened windows** by default (safer and less surprising during intentional side-by-side drag-and-drop workflows), and optionally make "deduplicate on navigation" a configurable setting in Milestone 0.6.
