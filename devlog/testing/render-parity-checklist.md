# Checking Rendering Changes

## Automated tests

```bash
cargo test -p vibe-engine --test render_features
```

See [rendering status](../status/rendering.md) for what they cover. They write their images to `target/render-tests/`, which is the quickest way to see the effect of a change.

## Capturing an example

Examples that use `Game` can save a frame. Run them from the repository root:

```bash
VIBE_RENDER_CAPTURE_PATH=/tmp/ssr.png VIBE_RENDER_CAPTURE_FRAME=90 cargo run --release -p ssr-demo
```

The example keeps running after it has saved the frame. Frame 90 gives TAA time to settle; the default is the first frame. `physics-demo` has its own renderer and cannot be captured this way.

To see engine warnings, add `RUST_LOG=warn`.

## Before merging a rendering change

1. The automated tests pass.
2. `all-features-demo`, `ssr-demo`, `shadow-demo` and `normal-mapping-demo` look right.
3. The changed feature has a test that fails without the change.
