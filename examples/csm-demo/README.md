# Cascaded shadow maps

Follow the shadows from the nearby pillars to the distant towers. The
renderer splits the camera view into regions called cascades so the sun can
cast detailed shadows near the camera while still covering distant objects.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The scene needs no separate asset download.

```bash
cargo run --release -p csm-demo
```

The scene uses the High preset for sun shadows. To compare presets, change
`SunShadows::of` in [main.rs](src/main.rs) and run again.

See [Shadows](../../docs/rendering/shadows.md).
