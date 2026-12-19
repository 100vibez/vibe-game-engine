# Temporal anti-aliasing

Inspect the thin poles, stripes and diagonal beam with temporal
anti-aliasing (TAA) enabled. Press T to turn it off and compare the
stair steps along the edges.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The scene needs no separate asset download.

```bash
cargo run --release -p taa-demo
```

T toggles TAA and F toggles fast approximate anti-aliasing (FXAA).
Selecting either method replaces the other. The overlay shows the current mode.

See [Anti-aliasing](../../docs/rendering/post-processing.md#anti-aliasing).
