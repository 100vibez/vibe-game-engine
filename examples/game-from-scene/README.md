# Load a scene from disk

The window shows red and blue cubes and a green sphere over a plane.
The game reads [main.vscene](assets/main.vscene) once at startup. Change
an object’s position in the file and restart to see the effect.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The scene file is included in this checkout.

```bash
cargo run --release -p game-from-scene
```

## Explore Relay

The second binary opens a ridge you can explore with a fly camera.
Generating the project for the first time uses Node.js 24 on your path.

```bash
cargo run --release -p game-from-scene --bin relay
```

Use W, A, S and D to move, Q and E to descend and climb, and hold the right
mouse button to look around. Press R to return to the opening view. See
[Explore Relay](../../docs/rendering/overview.md#explore-relay) for the
effect switches and instructions for opening the project in the editor.
