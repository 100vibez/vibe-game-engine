# Post-processing

Look for bloom around the emissive spheres, darkening in the corners
from screen-space ambient occlusion (SSAO), and smoother high-contrast
edges from fast approximate anti-aliasing (FXAA).

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The scene needs no separate asset download.

```bash
cargo run --release -p post-processing-demo
```

See [Post-processing](../../docs/rendering/post-processing.md).
