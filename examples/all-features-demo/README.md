# Museum lighting

Look for a gold sculpture surrounded by spheres. Compare the reflections on
the polished objects with the shading in the corners of the gallery.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The scene needs no separate asset download.

```bash
cargo run --release -p all-features-demo
```

[The render settings](src/main.rs) combine cascaded sun shadows, lamp and
contact shadows, ambient occlusion, indirect light from probes, screen-space
reflections, bloom, adapting exposure and temporal anti-aliasing (TAA).

See [Rendering overview](../../docs/rendering/overview.md).
