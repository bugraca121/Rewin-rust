# Contributing to Rewin

Thank you for your interest in contributing to Rewin!

## Core Priorities

Rewin is designed to stay **fast, native, and light**:

1. **Low RAM & CPU overhead** — Keep the core app in native Rust/Win32 rather than adding browser runtimes. Measure total usage across `rewin.exe`, `ffmpeg.exe`, the social worker, and (when open) WebView2 before claiming performance gains.
2. **Reliable background clipping** — Capture, global hotkeys, and active full recordings must survive window hide/minimize, alt-tabbing, and UI updates.
3. **No fake data or dead controls** — Do not add placeholder stats, non-functional buttons, or unverified game events.

## Official vs. Open-Source Configuration

Source builds intentionally run without the official beta backend. Keep credentials out of git:

- **Never commit** `.env` files, API keys, OAuth secrets, session binaries, personal recordings, backups, or installer outputs.
- Build-time variables `REWIN_SUPABASE_URL`, `REWIN_SUPABASE_PUBLIC`, and `REWIN_SUPABASE_ANON` are public client values only.
- Server-only secrets (`REWIN_YOUTUBE_SECRET`, Supabase admin/service keys) belong strictly in server environment secrets.

## Development Setup

Requirements (Windows 11 x64):

- Rust stable (`2024` edition, MSVC toolchain)
- Visual Studio C++ Build Tools & Windows SDK
- CMake
- Node.js 24 (for cloud function and PGlite SQL tests)
- FFmpeg with `ddagrab`, `h264_nvenc`, and `hybrid_fragmented` (for local capture testing)

## Verification Before Opening a Pull Request

Run these commands from the repository root:

```powershell
cargo fmt --all -- --check
cargo test --release --workspace --locked
cargo build --release --locked --bin rewin
cargo clippy --release --all-targets -- -D warnings
node cloud/youtube.test.mjs
```

If you modified `cloud/rewin.sql`, also run:

```powershell
cd cloud
npm install
npm test
```

If your change affects capture, audio, or tray lifecycle, manually test:

- Short and long replay clips (`F8`)
- Audio sync and mic noise suppression modes
- Full recording (`Ctrl + F10`) across alt-tab/focus loss
- Closing to tray and quitting via **Quit Rewin**

## License

Rewin's original code is licensed under [0BSD](LICENSE). By submitting a contribution, you agree that it may be distributed under the same license.
