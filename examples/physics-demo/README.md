# Falling cubes and spheres

Five cubes fall onto a platform. Watch the window title for the body
count and the vertical component of gravity.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The scene needs no separate asset download.

```bash
cargo run --release -p physics-demo
```

Press Space to drop another cube or S to drop a sphere. R clears the
bodies above the ground. Up adds one to vertical gravity, weakening the
initial downward pull. Down subtracts one. G restores normal gravity.

See [Physics](../../docs/systems/physics.md).
