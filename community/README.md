# Shared Social Models & Legacy Local Server (`community/`)

The `rewin-social` crate (`0BSD`, edition `2024`) lives in this workspace member.

- **`src/lib.rs`** — Shared data structures (`Post`, `Board`, `Op`, `Query`, `Tab`, preview dimensions, helpers) used by the desktop client and community feed.
- **`src/main.rs` (`Rewin-Ag` binary)** — Legacy local SQLite + `tiny_http` community server retained for historical reference and local integration testing (`tests/community.rs`).

> The online community in Rewin `0.9.0+` uses **Supabase** (see [`cloud/README.md`](../cloud/README.md)). Do **not** launch `Rewin-Ag` during normal desktop startup.
