# Scene serialization

Watch the terminal for the JSON size and component counts. The example
reads the JSON back and checks the scene name and entity count. It then
opens a window with the original scene.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The scene needs no separate asset download.

```bash
RUST_LOG=scene_test=info cargo run --release -p scene-test
```

One material contains sample texture paths for serialization. Those files
are absent by design, so you may see missing texture warnings.

See [Scene format](../../docs/scenes/scene-format.md).
