# Privacy & Data Handling

> **Live web version:** [bugraca121.github.io/Rewin-rust/privacy.html](https://bugraca121.github.io/Rewin-rust/privacy.html) · [Terms of Service](https://bugraca121.github.io/Rewin-rust/terms.html) · **Turkish companion:** [release/GIZLILIK.txt](release/GIZLILIK.txt)

This document explains what data Rewin processes locally and when you opt into online community or YouTube features. Contact: `bugraungor32@gmail.com`.

## Local Recording

- Rewin checks running applications and the foreground window title/executable locally to detect games.
- Video capture (`ddagrab` / `h264_nvenc`) and audio capture (`CPAL` / optional mic denoising) run entirely on your PC.
- When **Desktop** capture is enabled, notifications, other windows, and enabled audio sources are included in the rolling buffer. The **microphone starts off** by default.
- Settings (`settings.json`), capture error logs (`last-error.txt`), temporary 1-second MPEG-TS chunks (`ring-*`), and local session state live under `%LOCALAPPDATA%\Rewin\`.
- Exported MP4 clips default to `Videos\Rewin\`, with elimination markers stored in the adjacent `.rewin\` folder.
- Local clipping **does not require an account** and sends nothing over the network.

## Optional Community Features

- Account and social features use **Supabase** (official beta backend, or your own instance when self-hosting).
- Data stored for opted-in users includes username, authentication credentials, shared posts (video ID, title, duration, optional markers), likes, comments, and follow relationships.
- During account registration, a **SHA-256 hash of the client IP address** is checked against a server-side rate-limit quota (`rewin_signup_allowed`) to curb abuse.
- Other community members can view your profile, shared clips, and comments.

## YouTube Integration

- Rewin uses **YouTube Data API v3**. Connecting a Google account requests **only** the `https://www.googleapis.com/auth/youtube.upload` scope.
- On initial linking and refresh, the OAuth authorization code or refresh token passes through the `rewin-youtube-token` Supabase Edge Function to Google. The function sets `Cache-Control: no-store` and **does not log or store** those tokens in the database.
- Local refresh tokens and resumable upload metadata are encrypted with **Windows DPAPI** (tied to your Windows user account) and scoped to your Rewin account.
- Video bytes upload **directly from your PC to YouTube**. When **Also share on Rewin** is checked, only the YouTube video ID, title, duration, and optional markers are posted to the community feed. **Private** videos are never posted.
- Anyone with an **Unlisted** link can watch and forward the video.
- Thumbnails and the embedded player connect to Google services inside Microsoft Edge WebView2, which may process your IP address and player telemetry.

## Control & Deletion

- **Disconnect YouTube:** Go to **Community → My Profile → Disconnect** inside Rewin, and optionally revoke access at [Google Connections](https://myaccount.google.com/connections). Signing out of Rewin does **not** revoke YouTube access.
- **Delete clips & posts:** Remove community posts from **My Profile**. Manage or delete the underlying video in **YouTube Studio**. Local MP4 files stay on your disk until you delete them.
- **Uninstall:** Uninstalling Rewin leaves your saved clips, settings, and online account intact. On shared PCs, disconnect YouTube and sign out before uninstalling.
- **Data / account deletion requests:** Email `bugraungor32@gmail.com` with your Rewin username.

## Google API Services User Data Policy — Limited Use Disclosure

Rewin's use and transfer to any other app of information received from Google APIs will adhere to the [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy), including the Limited Use requirements.

## Third-Party Policies

- [YouTube Terms of Service](https://www.youtube.com/t/terms)
- [Google Privacy Policy](https://policies.google.com/privacy)
- [Google API Services User Data Policy](https://developers.google.com/terms/api-services-user-data-policy)
- [Supabase Privacy Policy](https://supabase.com/privacy)
