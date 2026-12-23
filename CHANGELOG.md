# Changelog

All notable changes to **Rewin** are documented in this file.

## [v0.9.2-beta] — 2026-12-24

### Added
- **Multi-language desktop UI (5 languages):**
  - Added **English**, **German**, **Russian**, and **Japanese** alongside the default **Turkish** interface via a zero-dependency compile-time translation module (`src/i18n.rs`).
  - Added a globe-icon language selector dropdown in **Clips & capture** (`Settings`) that switches the UI language immediately without restarting active capture or recordings.
  - Added backward-compatible `lang` field (`#[serde(default)]`, defaults to `tr`) in `settings.json`.
  - Automatically selects `Yu Gothic UI` for Japanese (Kanji/Kana) and `Segoe UI` for Latin/Turkish/German/Cyrillic text in Win32 GDI rendering.
  - Added `i18n::tests::all_languages_translate_core_labels` and extended `draw::native_navigation` to smoke-render all five languages.

### Known Notes
- Saved MP4 filename tags (`Klip`, `Kayıt`, `Eleme`, `Oyun sonu`) remain unchanged to preserve library filtering and kill marker compatibility.
- Secondary backend error messages, `player.rs` warnings, `social.rs` loading labels, and `youtube.rs` embedded player status strings remain in Turkish in this release; an existing low-VRAM banner updates on the next launch after changing language.
- Visual text truncation/spacing across German, Russian, and Japanese has only been offscreen-rendered in unit tests and welcomes community feedback.
- Installer remains unsigned; verify via `SHA256SUMS.txt`.

## [v0.9.1-beta] — 2026-12-24

### Added
- **Selectable Low-GPU Mode (`Standard` default unchanged):**
  - Added backward-compatible (`#[serde(default)]`) `profile`, `low_preset`, and `low_gpu_tip_dismissed` fields to `Settings`. Existing `settings.json` configs continue running in `Standard` mode with identical FFmpeg arguments.
  - Added three presets for older/lower-VRAM GPUs: **`720p · 30 FPS · 7 Mbps`** (default), **`720p · 60 FPS · 10 Mbps`**, and **`1080p · 30 FPS · 12 Mbps`**.
  - Added runtime FFmpeg capability probing (`-encoders`, `-h encoder=...`) executed only when Low-GPU Mode is selected.
  - Added tuned H.264 + NV12 encoder profiles:
    - `h264_nvenc`: fastest supported preset (`p1`→`p2`→`hp`→`fast`), `ull`/`ll` tune, `-rc vbr`, `-bf 0`, `-rc-lookahead 0`, `-spatial-aq 0`, `-temporal-aq 0`, `-surfaces 2`, `-delay 0`. Keeps native/equal resolution strictly on the D3D11 GPU surface (no `hwdownload`, no `-pix_fmt nv12` crash on hardware frames).
    - `h264_amf`: `ultralowlatency`/`lowlatency` usage, `speed` quality/preset, `vbr_peak`, `preanalysis 0`, `vbaq 0`, `-bf 0`.
    - `h264_qsv`: `veryfast` preset, `look_ahead 0`, `async_depth 1`, `-bf 0`.
    - `libx264` last-resort fallback: `ultrafast`, `zerolatency`, bounded `-threads`, with an in-app warning banner.
  - Added vendor-ordered hardware fallback chain (`NVIDIA`: NVENC → QSV → AMF → x264; `AMD`: AMF → QSV → NVENC → x264; `Intel`: QSV → NVENC → AMF → x264) with `750 ms` startup health check, full process cleanup (no orphan `ffmpeg.exe`), and `last-fallback.txt` logging.
  - Lightweight audio (`112 kbps` AAC), reduced muxing queue (`-max_muxing_queue_size 64`), and `2s` GOP (`FPS × 2`) for fast clip cutting.
  - Throttled background polling (`WM_TIMER` `250 ms` → `1000 ms` while hidden/minimized) and disabled `16 ms` slide/scroll animations while Low-GPU Mode is enabled.
  - Added dismissible Low-GPU Mode hint triggered (without forcing) on `≤ 4 GB` dedicated VRAM (read via true 64-bit DXGI `DedicatedVideoMemory`, avoiding WMI's 4 GB overflow) or repeated capture failures/stalls.
- **GitHub Pages documentation site (`docs/`):** Published live homepage, Privacy Policy (with Google API Limited Use disclosure), and Terms of Service.

### Known Notes
- On FFmpeg 9.1 (`gyan.dev`) with tested NVIDIA drivers, `scale_d3d11` fails with `0x80070057` on `ddagrab` surfaces (`hwmap=derive_device=cuda` returns `-40`), so scaled Low-GPU presets (`720p` on a `1080p` display) use `hwdownload,format=bgra,scale=...:flags=fast_bilinear:threads=2,format=nv12`. Matching/native presets (`1080p @ 30` on `1080p`) remain zero-copy D3D11.
- AMF and QSV flags were verified against FFmpeg's encoder help output; live validation on AMD/Intel hardware is still pending.
- FFmpeg 9.1 moved `-thread_queue_size` from input to muxer output, so `-max_muxing_queue_size 64` is used for broad FFmpeg compatibility.
- Installer remains unsigned; verify via `SHA256SUMS.txt`. Desktop UI is currently in Turkish.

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
