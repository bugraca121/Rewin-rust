<p align="center">
  <img src=".github/assets/banner.svg" alt="Rewin — Lightweight, GPU-accelerated game clipping &amp; screen recording for Windows" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/bugraca121/Rewin-rust/releases/tag/v0.9.1-beta">
    <img src="https://img.shields.io/badge/release-v0.9.1--beta-ff9b47?style=flat-square&labelColor=1c1e24" alt="Release v0.9.1-beta" />
  </a>
  <img src="https://img.shields.io/badge/platform-Windows%2011%20x64-30333d?style=flat-square&labelColor=1c1e24" alt="Windows 11 x64" />
  <img src="https://img.shields.io/badge/built%20with-Rust%202024-d46f3c?style=flat-square&labelColor=1c1e24" alt="Built with Rust 2024" />
  <img src="https://img.shields.io/badge/encoder-NVIDIA%20NVENC-57dea3?style=flat-square&labelColor=1c1e24" alt="NVIDIA NVENC" />
  <a href="LICENSE">
    <img src="https://img.shields.io/badge/license-0BSD-a4a7b4?style=flat-square&labelColor=1c1e24" alt="License 0BSD" />
  </a>
</p>

<p align="center">
  <strong>Save the last 30 seconds of gameplay with one hotkey.</strong><br/>
  A lightweight, native Win32 replay buffer, full-session recorder, clip library, and optional community client written in Rust.
</p>

<p align="center">
  <a href="https://bugraca121.github.io/Rewin-rust/"><strong>🌐 Website</strong></a>
  &nbsp;·&nbsp;
  <a href="https://github.com/bugraca121/Rewin-rust/releases/download/v0.9.1-beta/Rewin-0.9.1-Windows-x64-Setup.exe"><strong>⬇ Download Installer (Beta)</strong></a>
  &nbsp;·&nbsp;
  <a href="GUIDE.md">User Guide</a>
  &nbsp;·&nbsp;
  <a href="#build-from-source">Build from Source</a>
  &nbsp;·&nbsp;
  <a href="https://bugraca121.github.io/Rewin-rust/privacy.html">Privacy</a>
  &nbsp;·&nbsp;
  <a href="https://bugraca121.github.io/Rewin-rust/terms.html">Terms</a>
  &nbsp;·&nbsp;
  <a href="SECURITY.md">Security</a>
  &nbsp;·&nbsp;
  <a href="CHANGELOG.md">Changelog</a>
  &nbsp;·&nbsp;
  <a href="KILAVUZ.md">Türkçe Kılavuz</a>
</p>

---

> **Beta notice:** The `v0.9.1-beta` installer is **unsigned** and targets Windows 11 x64. Standard mode uses an H.264 NVENC-capable NVIDIA GPU; optional **Low-GPU Mode** adds capability-probed encoder fallback (`NVENC → AMF → QSV → x264`). No account is required for local recording. The desktop UI in `0.9.1 Beta` is currently in **Turkish**; documentation and contributor templates in this repository are in **English** (see [KILAVUZ.md](KILAVUZ.md) for the Turkish manual).

## Why Rewin?

Most clipping apps ship an entire browser runtime just to sit in the system tray. Rewin is built around a **small native footprint** and **fast, reliable capture**:

- **Zero Electron overhead** — Native Win32/GDI interface; WebView2 is only created when playing embedded YouTube clips and released when the window is hidden or minimized.
- **Disk-backed 1-second ring buffer** — Encoded MPEG-TS chunks live on disk instead of RAM, keeping memory usage bounded even with long replay durations (up to **300 seconds**).
- **Direct GPU capture path** — At native resolution, FFmpeg captures frames with `ddagrab` (DXGI Desktop Duplication) and feeds them straight into `h264_nvenc` with zero-delay low-latency tuning.
- **No re-encoding on clip save** — Pressing your hotkey remuxes completed 1-second chunks into a clean `.mp4` instantly.
- **Privacy-first by default** — Everything stays local until you choose to share. Your microphone starts muted, and there is no mandatory sign-in.

## Key Features

| Area | What you get |
| --- | --- |
| **Instant Replay & Recording** | Automatic ring buffer (`1–300 s`, default `30 s`) saved with **F8** (customizable hotkey). Simultaneous full-session recording with **Ctrl + F10**. Optional clip-on-game-exit. |
| **Low-GPU Mode (Optional)** | Switch between **Standard** (default, unchanged) and **Low-GPU Mode** (`720p @ 30/60 FPS`, `1080p @ 30 FPS`, H.264 + NV12, `~112 kbps` AAC, `2s` GOP, reduced queues, `NVENC → AMF → QSV → x264` fallback, and throttled tray timers). Includes a dismissible tip on `≤ 4 GB` VRAM GPUs or repeated capture stalls. |
| **Smart Game Detection** | **47 built-in games** detected automatically by foreground executable, plus a custom `.exe` picker. Game-only mode pauses the encoder when no game is focused. |
| **CS2 Kill Markers** | Optional [Counter-Strike 2 Game State Integration](src/cs2.rs) (`127.0.0.1:38942/rewin`) automatically clips and timestamps your live eliminations. Add or delete manual markers for any game (stored in `.rewin/` next to videos). |
| **Multi-Source Audio & Denoising** | Capture system/game audio, a second output device (e.g., voice chat), and your microphone with independent `0–200%` gain controls mixed to stereo AAC (`48 kHz`, `160 kbps`). Built-in microphone noise suppression: **Off**, **Light** (WebRTC via `sonora`), or **RNNoise** (via `nnnoiseless`). |
| **Built-In Library & Player** | Search clips by filename, filter by game, sort by duration or size, jump directly to kill markers, or reveal files in Explorer. |
| **Optional Community & YouTube** | Share clips to a Supabase-backed community feed via **YouTube Studio link paste** or **direct resumable YouTube upload** (OAuth 2.0 + PKCE, tokens protected with Windows DPAPI). |
| **Safe Background Operation** | Closing the window hides Rewin to the system tray while capture and hotkeys keep running. FFmpeg is attached to a Windows Job Object (`KILL_ON_JOB_CLOSE`) so encoders cannot leak if the process exits unexpectedly. |

## How It Works

```mermaid
flowchart LR
    subgraph Capture["Capture & Encoding"]
        A["Display (ddagrab)"] --> C["FFmpeg h264_nvenc<br/>p4 · low-latency · VBR"]
        B["CPAL Audio 48 kHz<br/>Sys · 2nd Out · Mic"] --> D["Optional Mic Denoise<br/>WebRTC / RNNoise"]
        D --> E["AAC 160 kbps<br/>(s16le pipe)"]
        E --> C
    end

    C --> F["1s MPEG-TS Ring Buffer<br/>(%LOCALAPPDATA%\\Rewin\\ring-*)"]
    F -->|"Older than clip window"| X["Auto-pruned"]
    F -->|"F8 / Full Recording Stop"| G["Stream-copy Remux<br/>(no re-encode)"]
    G --> H["MP4 Clip<br/>(Videos\\Rewin)"]
    I["CS2 GSI / Manual"] -.->|"Offsets"| J[".rewin/ Markers"]
```

- At **native resolution**, `ddagrab` hands frames directly to `h264_nvenc` (no CPU frame scaling).
- When downscaling/scaling is selected (`360p`–`2160p`), FFmpeg downloads frames to CPU memory and scales with `fast_bilinear`.
- Audio filtering applies **only to the microphone** (when enabled and gain > 0); game and chat outputs remain untouched.

## Download & Quick Start

1. Download **[Rewin-0.9.1-Windows-x64-Setup.exe](https://github.com/bugraca121/Rewin-rust/releases/download/v0.9.1-beta/Rewin-0.9.1-Windows-x64-Setup.exe)** from the [v0.9.1-beta release](https://github.com/bugraca121/Rewin-rust/releases/tag/v0.9.1-beta).
2. Run the installer. It installs per-user (no admin prompt required) and automatically downloads & SHA-256 verifies **FFmpeg 9.0.2 Essentials** (~115 MB).
3. Launch **Rewin**. Desktop capture + default system audio start buffering immediately for **30 seconds** at native resolution, **60 FPS**, and **14 Mbps**. The microphone starts **off**.
4. Press **F8** to save a replay clip, or **Ctrl + F10** to start/stop a full recording.

> **Portable usage:** Place an `ffmpeg.exe` build with `ddagrab`, `h264_nvenc`, and `hybrid_fragmented` support next to `Rewin.exe` (or on `PATH`). WinGet Gyan FFmpeg installs are also discovered automatically.

### Default Controls

| Control | Action |
| --- | --- |
| `F8` *(customizable)* | Save the last `N` seconds as an MP4 clip (default `30 s`, range `1–300 s`). |
| `Ctrl + F10` | Start or stop a full-length recording (you can still take replay clips while recording). |
| `Space` / Click video | Play or pause inside the built-in player. |
| `←` / `→` | Seek backward or forward by 5 seconds. |
| `Close (×)` / `Esc` | Hide to the system tray (capture and hotkeys continue) or return to the library from the player. |
| `Tray → Quit` | Finish any active full recording and exit completely. |

### Capture Options

- **Resolution:** Native, `360p`, `480p`, `540p`, `720p`, `900p`, `1080p`, `1440p`, `2160p` (aspect ratio preserved)
- **Frame Rate:** `24`, `30`, `48`, `50`, `60`, `75`, `90`, `100`, `120`, `144`, `165`, `180`, `240` FPS
- **Video Bitrate:** `4–80 Mbps` (at `22 Mbps`, 1 minute uses ~165 MB and continuous buffering writes ~9.9 GB/hour to temp disk)
- **CLI flag:** `Rewin.exe --tray` starts minimized to the system tray

## Supported Games

Rewin automatically recognizes **47 games** out of the box and lets you add or remove any custom `.exe` from the Games screen.

<details>
<summary><strong>View all 47 built-in games</strong> (source: <code>src/games.rs</code>)</summary>

Apex Legends · Battlefield 2042 · Battlefield 6 · BeamNG.drive · Brawlhalla · Buckshot Roulette · Call of Duty · CS2 *(+ optional kill markers)* · CSGO · Cyberpunk 2077 · Dead by Daylight · Destiny 2 · Dota 2 · Elden Ring · Euro Truck Simulator 2 · FEAR 2 · FiveM · Fortnite · Forza Horizon 5 · Garrys Mod · Geometry Dash · GTA IV · GTA V · Hearts of Iron IV · Helldivers 2 · League of Legends · Left 4 Dead 2 · Lethal Company · Marvel Rivals · Minecraft · osu! · Overwatch · Palworld · PAYDAY 2 · PUBG · Rainbow Six Siege · Red Dead Redemption 2 · REPO · Roblox · Rocket League · Rust · sbox · Terraria · The Witcher 3 · ULTRAKILL · Valorant · War Thunder

</details>

## Requirements

| Component | Requirement |
| --- | --- |
| **OS** | Windows 11 x64 (`10.0.22000+`) |
| **GPU** | NVIDIA GPU with H.264 NVENC and up-to-date driver (AMD/Intel encoders are not currently supported) |
| **FFmpeg** | Build with `ddagrab`, `h264_nvenc`, and `hybrid_fragmented` (installed & verified automatically by Setup) |
| **WebView2** | Optional — Microsoft Edge WebView2 runtime for embedded YouTube playback inside the Community feed |

## Build from Source

Prerequisites on **Windows 11 x64**: **Rust stable** (edition `2024`, MSVC toolchain), **Visual Studio C++ Build Tools**, **Windows SDK**, and **CMake** (plus **Node.js 24** for cloud function/SQL tests).

```powershell
# Format check & unit tests
cargo fmt --all -- --check
cargo test --release --workspace --locked

# Build the release binary -> target\release\rewin.exe
cargo build --release --locked --bin rewin

# Lint check
cargo clippy --release --all-targets -- -D warnings

# Optional: cloud function mock tests (Node 24)
node cloud/youtube.test.mjs
```

For Postgres/RLS schema tests (using PGlite):

```powershell
cd cloud
npm install
npm test
```

See [GUIDE.md](GUIDE.md) for optional hardware-backed tests (`REWIN_TEST_VIDEO`) and [release/YAYIN.md](release/YAYIN.md) for building the Inno Setup installer.

## Self-Hosting the Optional Community Server

Source builds run in **local-only mode** out of the box—the official beta backend config is not committed to this repository. Self-built binaries keep social session data isolated under `%LOCALAPPDATA%\Rewin\social-dev`.

1. **Supabase schema & registration function:** Review and apply [cloud/rewin.sql](cloud/rewin.sql) to your Supabase project, then deploy [cloud/register.ts](cloud/register.ts) as `rewin-register`. Keep the service/admin key server-side only.
2. **Build-time public client variables:** Before compiling, set these in PowerShell (public client values only—never pass secrets here):
   ```powershell
   $env:REWIN_SUPABASE_URL    = "https://your-project.supabase.co" # no trailing slash
   $env:REWIN_SUPABASE_PUBLIC = "your-publishable-key"
   $env:REWIN_SUPABASE_ANON   = "your-anon-jwt"
   cargo build --release --locked --bin rewin
   ```
3. **YouTube direct upload (optional):** Follow the [Developer Google OAuth setup](GUIDE.md#developer-google-oauth-setup). Deploy [cloud/youtube.ts](cloud/youtube.ts) as `rewin-youtube-token` with server-side secrets `REWIN_YOUTUBE_CLIENT_ID` (matching `public.rewin_youtube_config.client_id`) and `REWIN_YOUTUBE_SECRET`.
4. **Verify:** Run `node cloud/youtube.test.mjs` with Node 24.

## Privacy & Beta Notes

- **Local files:** Settings, temporary ring chunks, and error logs live in `%LOCALAPPDATA%\Rewin\` (`settings.json`, `last-error.txt`). Saved clips default to `Videos\Rewin\`, with kill markers in `.rewin\`.
- **Direct YouTube upload status:** During beta, direct OAuth uploads are restricted to **Google test users**. Everyone else can upload via **YouTube Studio** and paste the link into Rewin.
- **Token handling:** When linking Google, only the `youtube.upload` scope is requested. OAuth code exchange and refreshes pass through the Supabase Edge Function without being stored in the database; refresh tokens are encrypted locally via **Windows DPAPI**.
- **Account recovery:** Usernames are permanent (`3–22` chars: lowercase `a–z`, `0–9`, `_`) and password reset is not yet implemented. See [PRIVACY.md](PRIVACY.md) and [SECURITY.md](SECURITY.md) for full details.
- **Integrity:** Release `v0.9.1-beta` is unsigned. Always verify the installer against `SHA256SUMS.txt` attached to the release assets.
- **Note on `v0.9.0-beta` tag:** The earlier `v0.9.0-beta` git tag predated commit `e8fe7ea`; starting with `v0.9.1-beta`, tags point directly to their complete source commit.

## Repository Layout

| Path | Description |
| --- | --- |
| [`src/`](src/README.md) | Main Win32/GDI desktop app (`app.rs`, `capture.rs`, `audio.rs`, `denoise.rs`, `games.rs`, `cs2.rs`, `markers.rs`, `library.rs`, `player.rs`, `draw.rs`, `ui.rs`, `social.rs`, `cloud.rs`, `upload.rs`, `youtube.rs`) |
| [`community/`](community/README.md) | Shared data models (`rewin-social`) and legacy local test server |
| [`cloud/`](cloud/README.md) | Supabase SQL schema (`rewin.sql`), Edge Functions (`register.ts`, `youtube.ts`), and automated tests |
| [`release/`](release/README.md) | Inno Setup script (`Rewin.iss`), build script (`build.ps1`), and third-party license/release notes |
| [`tests/`](tests/README.md) | Integration tests |
| [`docs/`](docs/) | Static GitHub Pages site (homepage, Privacy Policy, Terms of Service) |
| [`GUIDE.md`](GUIDE.md) · [`KILAVUZ.md`](KILAVUZ.md) | Full user & developer guide (English & Turkish) |
| [`PRIVACY.md`](PRIVACY.md) · [`SECURITY.md`](SECURITY.md) · [`CHANGELOG.md`](CHANGELOG.md) | Privacy policy, security model, and release history |

## Contributing

Contributions are welcome! Please read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request. Never commit `.env` files, API keys, OAuth secrets, local sessions, or personal video captures.

## License

Rewin's original source code is licensed under the **[BSD Zero Clause License (0BSD)](LICENSE)** — you may copy, modify, and distribute it for any purpose, including commercial use.

Third-party libraries and FFmpeg remain under their respective licenses:
- Audio denoising notices (`nnnoiseless` / RNNoise, `sonora` / WebRTC NS): [AUDIO-LICENSES.txt](AUDIO-LICENSES.txt)
- Bundled Rust crates: [`release/dasp.txt`](release/dasp.txt), [`release/webview2-rs.txt`](release/webview2-rs.txt), [`release/windows-rs.txt`](release/windows-rs.txt)
