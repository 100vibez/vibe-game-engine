# Fog

Compare the closest row of objects with the rows behind it. The scene
uses exponential squared fog with height falloff. Look for the change in
contrast from the bases of the columns to their tops.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The scene needs no separate asset download.

```bash
cargo run --release -p fog-demo
```

See [Fog](../../docs/rendering/post-processing.md#fog).
