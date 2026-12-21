# Decal prototype (#818), not for merging

Standalone wgpu program for the decal study (`devlog/research/study-decals.md`).
Run from this folder: `cargo run --release -- cpu out`, `-- steps out`, `-- timing 1920 1080 out`,
`-- timing 3840 2160 out`, `-- coverage 1920 1080 out`. GPU runs take under a minute each.

The trail measurement is `decal_trail_scratch` in `crates/vibe-engine/tests/render_features/`:
`cargo test -p vibe-engine --test render_features decal_trail_scratch -- --ignored --nocapture`.
