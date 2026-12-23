# Security Policy

## Reporting a Vulnerability

Please **do not** open a public GitHub issue for security vulnerabilities involving credentials, authentication bypass, privilege escalation, or user data exposure.

Instead, report vulnerabilities privately via **GitHub Security Advisories** (if enabled on the repository) or contact the maintainer through the support address listed on the app's consent screen. Include:

- Affected version / commit SHA
- Minimal reproduction steps
- Potential impact

## Security Model & Boundaries

- **Official vs. open-source builds:** The public repository contains **no backend secrets**. Self-built binaries read only public client variables (`REWIN_SUPABASE_URL`, `REWIN_SUPABASE_PUBLIC`, `REWIN_SUPABASE_ANON`) at compile time and isolate sessions under `%LOCALAPPDATA%\Rewin\social-dev`.
- **Server-only secrets:** Supabase service-role keys and `REWIN_YOUTUBE_SECRET` stay strictly inside server Edge Function secrets.
- **Local secret protection:** Stored community session tokens and Google refresh tokens are encrypted with **Windows DPAPI** (`CryptProtectData` / `CryptUnprotectData`), bound to the current Windows user.
- **OAuth flow:** Google linking uses native desktop OAuth 2.0 with **PKCE** and an ephemeral loopback redirect (`127.0.0.1:<port>`). The `rewin-youtube-token` Edge Function verifies Supabase Auth tokens on every request and returns `Cache-Control: no-store`.
- **Process isolation:** `ffmpeg.exe` is bound to a Windows Job Object with `JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE` so it terminates automatically if the main process exits unexpectedly.

## Supported Versions & Binary Verification

| Version | Status |
| --- | --- |
| `0.9.1-beta` | Current public beta (unsigned installer) |
| `0.9.0-beta` | Previous beta release (unsigned installer) |

Always verify downloaded installers against `SHA256SUMS.txt` attached to the official release:

```powershell
Get-FileHash .\Rewin-0.9.1-Windows-x64-Setup.exe -Algorithm SHA256
```
