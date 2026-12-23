# Rewin 0.9.0 — User & Developer Guide

> **Looking for Turkish?** See [KILAVUZ.md](KILAVUZ.md).  
> **Note:** The `v0.9.0-beta` desktop interface is currently in Turkish. Installer builds download and SHA-256 verify **FFmpeg 9.0.2 Essentials** (~115 MB). Direct YouTube uploads are limited to Google test accounts during beta.

Rewin is a lightweight Windows game clipper and screen recorder written in Rust. When launched, it maintains a rolling buffer of your selected duration so you can save past moments instantly. Browse recordings in **Library** (*Kütüphanem*) and click any game clip, desktop clip, or full recording to play it right inside Rewin.

## Table of Contents

- [Menu & Library](#menu--library)
- [Your First Clip](#your-first-clip)
- [Watching Clips & Kill Markers](#watching-clips--kill-markers)
- [Audio Sources & Mic Noise Suppression](#audio-sources--mic-noise-suppression)
- [Video Quality & Performance](#video-quality--performance)
- [Games & CS2 Integration](#games--cs2-integration)
- [Online Community & YouTube Sharing](#online-community--youtube-sharing)
  - [Direct Upload to YouTube](#direct-upload-to-youtube)
  - [Developer Google OAuth Setup](#developer-google-oauth-setup)
  - [Sharing via YouTube Studio](#sharing-via-youtube-studio)
- [Files, Configuration & Building](#files-configuration--building)

---

## Menu & Library

- Click the arrow in the top-left corner to collapse the sidebar. Hover over any icon to reveal its label.
- Use the top bar to adjust **resolution**, **frame rate**, and **video bitrate**. These settings are locked while a full recording is running.
- **Search** matches video filenames. The game filter reads the game tag Rewin writes into filenames; untagged files appear under **Other** (*Diğer*).
- Sorting by **Longest** (*En uzun*) reads video durations in the background. Scroll with the mouse wheel or click the scrollbar track on the right.
- Hover over a video card to reveal its `⋮` menu: **Share** opens the sharing flow, and **Show in folder** selects the file in Windows Explorer.
- In **Community** (*Topluluk*), the top-right account button opens your profile or signs you out.
- Closing the window hides Rewin to the system tray. Use **Quit Rewin** (*Rewin'den çık*) from the tray menu to stop recording and exit completely.

---

## Your First Clip

1. Launch **Rewin.exe**. With **Desktop** (*Masaüstü*) enabled, your selected monitor, cursor, and enabled audio sources enter the rolling buffer—including notifications and other visible windows.
2. To record **only games**, toggle **Desktop** off in the left rail. Rewin starts capturing automatically when a recognized game enters the foreground and stops the encoder while you are on the desktop.
3. Open **Capture & recording → Clip hotkey** (*Klip ve kayıt → Klip tuşu*) and press your desired key or combination. Default is **F8**. Pick another key if Windows or another app claims it.
4. Select a **Clip duration** (*Klip süresi*) or choose custom (`1–300` seconds), press `Enter` to confirm, or `Esc` to cancel.
5. Press your hotkey in-game. Rewin exports the last `N` seconds as an `.mp4`. If the buffer counter in the bottom-left hasn't filled yet, Rewin saves everything buffered so far.

| Command | Action |
| --- | --- |
| `F8` *(or custom hotkey)* | Save the selected replay duration (default `30 s`). |
| `Ctrl + F10` | Start or stop a full-length recording (replay clips still work during recording). |
| Close button (`×`) or `Esc` on home | Hide to the system tray. Capture and hotkeys keep running. |
| Minimize (`−`) | Minimize to the taskbar (player and community UI resources are released). |
| **Quit Rewin** *(tray menu)* | Finalize any active full recording and close the app. |

Click the tray icon (or run `Rewin.exe` again) to restore the hidden window. Right-click the tray icon to save a clip, toggle full recording, or quit.

---

## Watching Clips & Kill Markers

Click any clip in your library to open the built-in player:

- `Space` or clicking the video toggles play/pause.
- `←` / `→` jump backward or forward by 5 seconds.
- Click anywhere on the timeline to seek; press `Esc` to return to the library.

**Kill markers:**
- When **Games → CS2 kill clips** (*CS2 eleme klipleri*) is enabled, live CS2 clips and full recordings automatically record elimination timestamps. Library thumbnails show the count, and the player lists each marker so you can jump straight to the action.
- Timestamps come from CS2's Game State Integration payloads and may differ slightly from the exact visual frame. Multiple kills in the same update are grouped into a single marker with a count.
- Legacy automatic `CS2 - Eleme` clips display an **Estimated** (*Tahmini*) marker placed five seconds before the end of the clip.
- For any game, pause playback and click **+ Add elimination** (*+ Eleme ekle*) to add a manual marker. Use the trash icon to remove an individual marker.
- Markers are saved in a `.rewin/` directory alongside your videos. Keep that folder with your clips (and preserve filenames) if you move them.

---

## Audio Sources & Mic Noise Suppression

- **System and game audio** defaults to the Windows default output device. If a game plays through another device, select it explicitly.
- **Second output** lets you include a separate channel (for example, voice chat routed to another output). Avoid selecting the same output device twice.
- **Microphone** starts **Off**. Choose your input device to record your voice. Set any row to **Off** to exclude it.
- Adjust each source's gain independently from `0%` to `200%` without modifying Windows volume levels. All enabled sources are mixed into a single stereo AAC track (`48 kHz`, `160 kbps`).

**Troubleshooting silent recordings:** Play audio while capture is active and check the live level meter on that row. If the bar doesn't move, verify which output device the game uses in Windows Sound Mixer. Device changes and reconnects are checked every few seconds. If your mic isn't listed, check Windows microphone permissions for desktop apps. In game-only mode, audio capture pauses when you switch away from the game.

### Microphone Noise Suppression

Under **Audio sources → Microphone → Noise suppression**, Rewin provides three modes (persisted across restarts). Filtering applies **only** when the microphone is enabled and its gain is above `0%`; game and second output audio are never filtered.

| Mode | Best for |
| --- | --- |
| **Off** | Raw microphone input (preserves stereo if available). |
| **Light** *(default)* | Low-CPU WebRTC noise suppressor (`sonora` / `sonora-ns`) for fans and steady background hum. |
| **RNNoise · High** | Local neural noise suppression (`nnnoiseless`) tuned to isolate speech. Switch to **Light** if speech clips. |

Both filters process the microphone in mono and output evenly to left and right channels. The meter reflects the filtered signal. Switching modes takes effect immediately without resetting the video ring buffer.

---

## Video Quality & Performance

- **Resolutions:** Native, `360p`, `480p`, `540p`, `720p`, `900p`, `1080p`, `1440p`, `2160p`. Width adapts automatically to the monitor's aspect ratio.
- **Frame rates:** `24`, `30`, `48`, `50`, `60`, `75`, `90`, `100`, `120`, `144`, `165`, `180`, `240` FPS. Actual smoothness depends on source FPS and GPU headroom.
- **Bitrates:** `4–80 Mbps`. Native resolution + `60 FPS` is a balanced starting point.
- **Encoding path:** At **native resolution**, FFmpeg routes DXGI Desktop Duplication (`ddagrab`) frames straight into `h264_nvenc` (`-preset p4 -tune ll -rc vbr -cq 21 -bf 0 -rc-lookahead 0 -delay 0`). Selecting a scaled resolution downloads frames and scales on the CPU (`fast_bilinear`, 2 threads).
- Changing monitor, resolution, FPS, bitrate, or audio device restarts capture and clears the ring buffer (finish any full recording first). Changing gain, clip duration, or hotkeys does **not** restart capture.
- **Bounded RAM & disk write estimate:** Compressed video lives in 1-second MPEG-TS chunks on disk and old chunks are pruned automatically. At `22 Mbps`, 1 minute takes ~165 MB and continuous recording writes ~9.9 GB/hour (actual size varies by scene).
- Clip end timing aligns with completion of the chunk containing your hotkey press, so a brief delay is normal. Export remuxes chunks directly to `.mp4` without re-encoding video.

---

## Games & CS2 Integration

Built-in recognition covers **47 games** (including CS2, Valorant, Fortnite, League of Legends, GTA V, Apex Legends, Elden Ring, Rocket League, Forza Horizon 5, Minecraft, and more—see [`src/games.rs`](src/games.rs) for the complete list). Open **Games → Add or remove game** and pick a running `.exe` to toggle custom games.

- **Desktop OFF (game-only mode):** Automatic capture pauses when the game loses focus (trailing frames may be saved) and resets when you return. Manual full recordings (`Ctrl + F10`) continue even when switching windows until you stop them.
- **Clip on game exit:** Saves the configured replay window when a recognized game exits or switches to another game. When Desktop capture is ON, games left in the background for a long time may be skipped to avoid saving pure desktop footage.
- **CS2 kill clips (optional):** Enabling the toggle writes `gamestate_integration_rewin.cfg` into your Steam library's `game/csgo/cfg` directory (restart CS2 afterward). Disabling removes the file only if unmodified. Events arrive locally on `127.0.0.1:38942/rewin`. When your live elimination count increases, Rewin waits up to 5 seconds (resetting on consecutive kills) and saves your clip. No other game currently supports automatic kill detection.

---

## Online Community & YouTube Sharing

Open **Community** (*Topluluk*) in Rewin. Register with a `3–22` character username (lowercase `a–z`, `0–9`, `_`) and a password of at least `10` characters (max `72` UTF-8 bytes). Sign in on another PC with the same credentials.

> **Important:** Usernames cannot be changed and email-based password recovery is not available in this beta. Store your password in a password manager.

### Direct Upload to YouTube

No extra tools or local config files are needed. During beta, direct upload requires a Google test account; otherwise use [YouTube Studio sharing](#sharing-via-youtube-studio).

1. Go to **Community → My Profile → Connect YouTube** (also reachable from the clip share dialog). Select the Google account owning your channel and grant `youtube.upload` permission. Connecting does not upload any video.
2. Open **Library → clip → Share → Direct upload**. Review the title, optional description, and double-check the video/audio for private info.
3. With **Unlisted** and **Also share on Rewin** selected, click **Upload and share**. Rewin uploads the original MP4 directly to YouTube, confirms visibility, then posts the video ID, title, duration, and any kill markers to Rewin.
4. Uncheck **Also share on Rewin** to upload solely to YouTube. **Private** videos are never posted to the community feed.
5. **Stay on the upload page during transfer.** Minimizing, hiding, or leaving interrupts the upload. Re-sharing the exact same file with identical title, description, and visibility resumes from the last received byte while the YouTube session remains valid (or reuses the saved video ID if only posting failed). Check YouTube Studio for duplicates before changing fields.

**Privacy details:** The authorization code (on connect) and refresh token (per upload) pass through Rewin's Supabase Edge Function to Google and are **not** stored in the database. Video bytes go directly to YouTube. Local refresh tokens and resume state are encrypted with **Windows DPAPI** and bound to your Rewin account. Signing out of Rewin does **not** revoke YouTube access—use **My Profile → Disconnect** and optionally revoke access in [Google Connections](https://myaccount.google.com/connections). Subject to the [YouTube Terms of Service](https://www.youtube.com/t/terms) and [Google Privacy Policy](https://policies.google.com/privacy).

### Developer Google OAuth Setup

For self-hosted deployments enabling direct YouTube uploads:

1. Create a project in [Google Cloud Console](https://console.cloud.google.com/projectcreate) and enable **YouTube Data API v3**.
2. Configure [Google Auth Platform](https://console.cloud.google.com/auth/branding) (app name, contact emails). Set **Audience → External**, add your account under **Test users**, and request **only** the `https://www.googleapis.com/auth/youtube.upload` scope under **Data Access**.
3. Under [Clients](https://console.cloud.google.com/auth/clients), create a **Desktop app** OAuth client. Keep the public **Client ID** and secret **Client secret** separate. Rewin uses Google's native desktop OAuth flow with PKCE and an ephemeral loopback redirect.
4. While in **Testing** mode (up to 100 test users), upload tokens expire after 7 days. Complete privacy policy, branding, and Google verification before moving to production.
5. Insert a single admin row into `public.rewin_youtube_config` with `client_id` set to your Desktop client ID (`singleton` defaults to `true`). No secrets belong in this table.
6. Set `REWIN_YOUTUBE_CLIENT_ID` (matching the table's `client_id`) and `REWIN_YOUTUBE_SECRET` in **Supabase Edge Functions → Secrets**. Deploy [`cloud/youtube.ts`](cloud/youtube.ts) as `rewin-youtube-token`. The function verifies Supabase Auth tokens on every request. Test locally with Node 24: `node cloud/youtube.test.mjs`.
7. After enabling, verify account linking, unlisted upload, and token refresh across restarts using the same build. Changing the Client ID requires users to disconnect and reconnect.

### Sharing via YouTube Studio

1. Open **Library → clip → Share** and inspect the video/audio for private information.
2. Click **Paste link → YouTube Studio** to open the upload page in your browser, and **Show file** to highlight the original MP4 for drag-and-drop.
3. Enable embedding on YouTube and choose **Unlisted** or **Public**.
4. Once processing completes, copy the video link back into Rewin's **YouTube link** field, edit the title (or leave blank to fetch YouTube's title), and click **Share on Rewin**.
5. Kill markers come from the local file—upload it uncut so timestamps align. You can also paste any existing YouTube link from **Community → Explore → + YouTube link** (without local markers).

New posts store only the YouTube video ID, title, duration, and optional markers in Supabase—no video re-encoding or cloud file storage. YouTube clips play via the official embed inside **Microsoft Edge WebView2** (with an **Open on YouTube** button if embedding is blocked). Deleting a post in **My Profile** removes it from Rewin only; manage the video itself in YouTube Studio.

---

## Files, Configuration & Building

- **Output folder:** Defaults to `Videos\Rewin`. To change it, quit Rewin completely and update `"folder"` in `%LOCALAPPDATA%\Rewin\settings.json` (e.g., `"D:/Clips"`).
- **Logs & state:** `%LOCALAPPDATA%\Rewin\last-error.txt` holds capture diagnostics. Official builds store social session state in `social/`; source builds use `social-dev/`.
- **Start in tray:** `Rewin.exe --tray`
- **Portable FFmpeg:** Place `ffmpeg.exe` (`ddagrab`, `h264_nvenc`, `hybrid_fragmented`) next to `Rewin.exe`, install via WinGet (`Gyan.FFmpeg`), or add it to `PATH`.

### Building & Testing

On Windows 11 x64 with Rust stable (MSVC), Visual Studio C++ Build Tools, Windows SDK, CMake, and Node 24:

```powershell
cargo fmt --all -- --check
cargo test --release --workspace --locked
cargo build --release --locked --bin rewin
cargo clippy --release --all-targets -- -D warnings
node cloud/youtube.test.mjs
```

For Postgres schema/RLS tests:

```powershell
cd cloud
npm install
npm test
```

For self-hosted Supabase env vars, see the [README](README.md#self-hosting-the-optional-community-server).

### Optional Hardware-Backed Tests

Ignored tests require `ffprobe` and briefly record your real screen and system audio into a temporary directory (deleted when finished). Supply at least a 6-second H.264 MP4 for the player check:

```powershell
$env:REWIN_TEST_VIDEO = 'D:\Clips\test.mp4'
cargo test --release -- --ignored --test-threads=1 --nocapture
```
