# Source Code Overview (`src/`)

Rewin's desktop application is written in Rust (`2024` edition) with a native Win32/GDI interface and no browser runtime for the main UI.

| File | Responsibility |
| --- | --- |
| `main.rs` | Entry point: launches `ui::run()` normally, or `social::worker()` when invoked with `--social-worker`. |
| `app.rs` | Persistent `Settings` (`%LOCALAPPDATA%\Rewin\settings.json`) and live `App` state machine (`configure`, `ensure_capture`, `tick`, `detect`, `request`, `toggle_record`, `shutdown`). |
| `capture.rs` | Spawns FFmpeg (`ddagrab` + `h264_nvenc`), manages the 1-second MPEG-TS disk ring buffer, binds FFmpeg to a Windows Job Object, and remuxes clips to MP4 without re-encoding. |
| `audio.rs` | Captures up to 3 audio sources via `CPAL` (`48 kHz` stereo), applies per-source `0–200%` gain, updates live meters, and pipes `s16le` PCM into FFmpeg. |
| `denoise.rs` | Lock-free microphone noise suppression switcher: `Off`, `Light` (WebRTC via `sonora` / `sonora-ns`), and `RnNoise` (`nnnoiseless`). |
| `games.rs` | Foreground executable detection (`47` built-in game profiles + custom `.exe` list). |
| `cs2.rs` | Optional Counter-Strike 2 Game State Integration config writer and local HTTP listener (`127.0.0.1:38942/rewin`). |
| `markers.rs` | Computes clip-relative elimination timestamps and persists markers in `.rewin/` alongside videos. |
| `library.rs` | Scans saved recordings, extracts video metadata/thumbnails, and handles search/filter/sort state. |
| `player.rs` | Built-in local video playback (Windows Media Foundation). |
| `youtube.rs` / `youtube.html` | Embedded YouTube playback inside Microsoft Edge WebView2 (created on demand and released when hidden/minimized). |
| `draw.rs` / `draw/community.rs` | Native Win32/GDI painting, layout, hover states, and hit-test regions for all screens and the community feed. |
| `ui.rs` | Window creation, DPI scaling, system tray icon, global hotkeys (`WM_HOTKEY`), timers, and input dispatch. |
| `social.rs` | Community UI controller and isolated background worker process. |
| `cloud.rs` | Supabase authentication, DPAPI-protected session storage, and community API requests (reads compile-time `REWIN_SUPABASE_*` env vars in open-source builds). |
| `upload.rs` | Google OAuth 2.0 + PKCE loopback flow, DPAPI-encrypted refresh token handling, and resumable YouTube uploads. |
| `check.rs` | Unit tests. |

> **Note:** Desktop UI strings in `0.9.0 Beta` are currently in Turkish.
