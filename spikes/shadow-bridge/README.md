# Spike #1263: walk on a shadow

Is it clear and pleasant to make a shadow with a light that you carry, and to walk on it?
Grey boxes, three rooms, throwaway code. It is not part of the demo.

```bash
cargo run --release -p shadow-bridge
```

| Key | What it does |
|-----|--------------|
| Click, Escape | holds the mouse, frees it |
| WASD, mouse, Space | walk, look, jump |
| E | takes the light, or sets it down on a pedestal in reach |
| F or right button | closes and opens the lid |
| Mouse wheel, or Z and X | holds the light nearer or farther |
| Q, C | turn the wheel (room 3) |
| R | the light goes back to the last pedestal, open |
| 1, 2, 3 | starts a room again; Enter goes on after the exit |
| T | changes the rule: `Lid` or `Time` |
| H, arrows | shows the numbers; up and down choose, left and right change |

Rule `Lid`: a closed lid keeps the solid shadow without a limit; opening it elsewhere lets go.
Rule `Time`: a solid shadow stays for 4 s after the light left, and fades. In both, what is
under the player stays. Falling brings the player and the light back to the last pedestal.

`shadow-bridge --capture <1 to 3> <file.mp4>` records a room played by a script (needs
`ffmpeg`). `cargo test -p shadow-bridge` plays the rooms without a window.

## What the engine lacked

- A mesh cannot be made or changed while the game runs: paths are drawn from narrow boxes.
- The scene renderer has no way to draw the world of a running game without a window: the
  capture copies boxes, lights and texts into a second world for each picture.
- A dark place without a sky needs the debug setting `uniform_sky` and a sun of zero.
