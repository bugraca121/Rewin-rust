# Installer & Release Packaging (`release/`)

> **Turkish release notes:** [YAYIN.md](YAYIN.md)

This folder contains the **Inno Setup** installer definition, build automation, and third-party license notices required for Windows packaging.

## Files

| File | Description |
| --- | --- |
| `build.ps1` | PowerShell `7.2+` build script: runs Rust & YouTube tests, compiles `rewin.exe`, collects crate licenses, invokes `ISCC.exe`, and generates `SHA256SUMS.txt`. |
| `Rewin.iss` | Per-user Inno Setup `6.7.4` script (`MinVersion=10.0.22000`, `x64compatible`). Downloads and SHA-256 verifies **FFmpeg 9.0.2 Essentials** (~115 MB) from `gyan.dev`. |
| `BASLAMADAN.txt` | Turkish pre-install notice bundled by `build.ps1`. |
| `GIZLILIK.txt` | Turkish privacy text bundled by `build.ps1` (English version: [`PRIVACY.md`](../PRIVACY.md)). |
| `YAYIN.md` | Turkish release checklist. |
| `dasp.txt`, `webview2-rs.txt`, `windows-rs.txt` | Third-party license notices appended to `LISANSLAR.txt` during packaging. |

## Building the Installer

Prerequisites on Windows 11 x64: Rust MSVC toolchain, Visual Studio C++ Build Tools, Windows SDK, CMake, Node.js 24, PowerShell `7.2+`, and **Inno Setup `6.7.4`** (`ISCC.exe` on `PATH` or under `target/dist-tools/inno`).

```powershell
# Full build + tests + dist\Rewin-<version>-Windows-x64-Setup.exe
./release/build.ps1

# Smoke test package (no shortcuts or uninstaller -> target\dist-tools\CheckSetup.exe)
./release/build.ps1 -Smoke -SkipBuild
```

> **Note:** When bumping FFmpeg in `Rewin.iss`, update the download URL, archive SHA-256, `ffmpeg.exe` SHA-256 (`EngineHash`), `ExternalSize`, and license notice together. Only use `-SkipBuild` after verifying the existing release binary is up to date.

## Before Removing Beta Label

- Sign both `Rewin.exe` and the final installer with a code-signing certificate, then regenerate `SHA256SUMS.txt`.
- Publish verified privacy policy, terms, and account-deletion pages on a verified domain.
- Complete Google OAuth verification for `youtube.upload` (end-to-end consent, unlisted upload, cross-account playback, disconnect, and delete tests).
- Audit Supabase signup quotas, RLS rules, and abuse-reporting workflows.
