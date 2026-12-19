# Screen-space reflections

Look for the coloured shapes reflected in the floor. Press R to switch
between screen-space reflections (SSR) and sky reflections alone, then
move to see how the reflected image changes at the edge of the view.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The scene needs no separate asset download.

```bash
cargo run --release -p ssr-demo
```

Move with the arrow keys, descend with Q and climb with E. Hold the right
mouse button and move the mouse to turn. A cycles anti-aliasing modes,
H toggles the depth view and D cycles the SSR debug modes.

See [SSR](../../docs/rendering/post-processing.md#ssr).
