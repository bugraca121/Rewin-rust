# Changelog

All notable changes to **Rewin** are documented in this file.

## [v0.9.0-beta] — 2026-12-23

First public open-source beta release for **Windows 11 x64** under the **0BSD** license.

### Added
- **Instant replay ring buffer:** Low-latency `ddagrab` → `h264_nvenc` capture writing 1-second MPEG-TS chunks to disk (`1–300 s`, default `30 s`, hotkey `F8`), exported to MP4 via stream-copy remuxing without re-encoding.
- **Full-session recording:** Simultaneous recording toggle via `Ctrl + F10`, unaffected by window hiding or focus loss.
- **Native Win32/GDI interface:** Compact dark UI with orange accents, collapsible sidebar, top-bar quality menu, system tray integration, and `--tray` startup flag.
- **Built-in library & player:** Search by filename, game filter, size/duration sorting, inline playback, timeline seeking, and Explorer reveal.
- **Multi-source audio & mic denoising:** Independent `0–200%` gain controls for system/game audio, a second output device, and microphone (`48 kHz` stereo AAC `160 kbps`), plus **Off**, **Light** (WebRTC via `sonora`), and **RNNoise** (`nnnoiseless`) mic noise suppression.
- **Game detection & CS2 kill markers:** `47` built-in game profiles, custom `.exe` picker, game-only pause mode, clip-on-game-exit, optional CS2 Game State Integration (`127.0.0.1:38942/rewin`), and manual markers stored in `.rewin/`.
- **Optional online community & YouTube sharing:** Supabase-backed feed with YouTube Studio link paste, embedded WebView2 playback, and direct resumable YouTube upload (PKCE OAuth 2.0 + Windows DPAPI token protection).
- **Windows installer:** Per-user Inno Setup package (`Rewin-0.9.0-Windows-x64-Setup.exe`) that downloads and SHA-256 verifies **FFmpeg 9.0.2 Essentials**.

### Known Beta Limitations
- Installer is **unsigned** (verify with `SHA256SUMS.txt`).
- Desktop UI in `0.9.0 Beta` is currently in **Turkish**.
- Direct YouTube uploads are limited to **Google test accounts** pending production OAuth verification.
- Username is fixed and email-based password reset is not yet implemented.
- Capture requires an **H.264 NVENC-capable NVIDIA GPU**.
- The `v0.9.0-beta` git tag predates the full source commit (`e8fe7ea`); use the `Rewin-0.9.0-source.zip` asset for the exact source snapshot.

### Documentation Updates (post-release on `main`)
- Translated and expanded the GitHub landing page, user guide (`GUIDE.md`), privacy notice (`PRIVACY.md`), security policy (`SECURITY.md`), contributing guide (`CONTRIBUTING.md`), module docs, SVG branding assets, and Issue/PR templates in English.
