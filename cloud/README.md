# Community Backend & Edge Functions (`cloud/`)

This directory contains the optional **Supabase** backend for Rewin's online community and direct YouTube OAuth exchange. Rewin works completely offline for local recording without deploying any of this.

## Files

| File | Purpose |
| --- | --- |
| `rewin.sql` | Postgres schema, Row Level Security (RLS) policies, signup quota RPC (`rewin_signup_allowed`), and `public.rewin_youtube_config`. |
| `register.ts` | Supabase Edge Function (`rewin-register`). Validates usernames (`^[a-z0-9_]{3,22}$`) and passwords (`>= 10` chars, `<= 72` UTF-8 bytes), checks IP SHA-256 quota, and creates users via the Admin API. |
| `youtube.ts` | Supabase Edge Function (`rewin-youtube-token`). Verifies Supabase Auth tokens, exchanges Google PKCE `authorization_code` or `refresh_token` grants, returns `Cache-Control: no-store`, and never logs or persists tokens. |
| `youtube.test.mjs` | Node 24 unit tests with mocked Google/Supabase responses. |
| `test.mjs` | Postgres schema and RLS tests powered by `@electric-sql/pglite`. |
| `package.json` | Dev dependency declaration for `npm test`. |

## Environment Variables & Secrets

### Compile-time client variables (public only)
Set these in PowerShell before running `cargo build --release --locked --bin rewin`:
- `REWIN_SUPABASE_URL` — HTTPS project URL without trailing slash
- `REWIN_SUPABASE_PUBLIC` — Supabase publishable key
- `REWIN_SUPABASE_ANON` — Supabase anon JWT

### Edge Function secrets (server-side only — never commit!)
- `REWIN_YOUTUBE_CLIENT_ID` — Must match `public.rewin_youtube_config.client_id`
- `REWIN_YOUTUBE_SECRET` — Google Desktop OAuth client secret
- Built-in Supabase variables (`SUPABASE_URL`, `SUPABASE_ANON_KEY`, `SUPABASE_SERVICE_ROLE_KEY`)

## Running Tests

```powershell
# YouTube Edge Function mock tests (Node 24)
node cloud/youtube.test.mjs

# Postgres schema & RLS tests
cd cloud
npm install
npm test
```

> **Caution:** Review diffs carefully before re-applying `rewin.sql` to an existing live database. See [GUIDE.md](../GUIDE.md#developer-google-oauth-setup) for Google Cloud Console setup.
