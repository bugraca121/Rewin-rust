## Summary

Describe what this pull request changes and why.

## Checks

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo test --release --workspace --locked`
- [ ] `cargo build --release --locked --bin rewin`
- [ ] `cargo clippy --release --all-targets -- -D warnings`
- [ ] `node cloud/youtube.test.mjs` *(if `cloud/` or upload code changed)*
- [ ] No secrets, `.env` files, personal clips, or session artifacts included
- [ ] Capture/audio/tray tested manually *(if runtime behavior changed)*

## Notes for Reviewers

Include any measurements (total across `rewin.exe`, `ffmpeg.exe`, worker, WebView2), known limitations, or follow-ups.
