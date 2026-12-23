# Integration Tests (`tests/`)

Contains end-to-end tests for the legacy local community server (`Rewin-Ag.exe`) paired with FFmpeg.

## Running

```powershell
# Standard workspace tests (skips #[ignore] tests)
cargo test --release --workspace --locked
```

`community.rs` is marked `#[ignore]` because it requires a built workspace (`cargo build --workspace --release`), `ffmpeg` on `PATH`, and a free local port:

```powershell
cargo build --workspace --release --locked
cargo test --release --test community -- --ignored --test-threads=1 --nocapture
```

For hardware-backed capture and player tests, see [GUIDE.md](../GUIDE.md#optional-hardware-backed-tests). For Supabase Edge Function and Postgres tests, see [`cloud/README.md`](../cloud/README.md).
