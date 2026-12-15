# Platformer

A small platformer in pixel art: a character runs and jumps over a level of tiles, with
physics in 2D. It is example 1 of [ADR-0014](../../docs/decisions/ADR-0014-2d-games.md), kept
small to learn from.

The level is 96 tiles long and 20 high. On the way to the flag at the far end are platforms of
bricks at three heights, three gaps, stairs of crates up and down, and a hill of two steps.

```bash
cargo run -p platformer
```

Run with the left and right arrows, or A and D. Jump with the space bar, the up arrow or W. A
fall into a gap puts the character back at the start.

## How it is made

| Part | Where | More about it |
|---|---|---|
| The frame: 480 × 270 pixels, shown as large as whole pixels allow: 4 times in a window of 1920 × 1080, 8 times in 3840 × 2160 | `render_config` in `src/lib.rs` | [A view of a fixed size](../../docs/rendering/sprites.md#a-view-of-a-fixed-size) |
| The level: clouds, ground and plants, three layers of a tile map | The scene `assets/level.vscene`, with the tiles in `assets/level/*.vtiles` | [Tile Maps](../../docs/rendering/tile-maps.md), [Scene Format](../../docs/scenes/scene-format.md) |
| The clouds, which go by at half the speed of the level, so they look far away | `Parallax` on the clouds in `assets/level.vscene` | [Layers that follow the camera](../../docs/rendering/sprites.md#layers-that-follow-the-camera) |
| The colliders of the ground | `TileColliders` of the engine, on the ground in `assets/level.vscene` | [Colliders from tile maps](../../docs/systems/physics.md#colliders-from-tile-maps) |
| The character: a dynamic body that runs and jumps, and a sprite that plays `idle`, `run`, `jump` and `fall` | `src/player.rs`, `assets/sprites/hero.vsheet` | [Sheets and Frame Lists](../../docs/rendering/sheets.md) |
| The camera, which follows the character to the edges of the level | `src/camera.rs` | [Pixel art](../../docs/rendering/sprites.md#pixel-art) |
| The pictures | `assets/sprites/*.png`, drawn by `draw_pictures.py` | |

The scene file has the level: the three layers, each at its depth, and the ground with
`TileColliders` ([Physics in 2D](../../docs/scenes/scene-format.md#physics-in-2d) in the scene
format). The game puts the camera and the character into the world in code: the character comes
only when the ground has its colliders.

**Physics.** The game depends on `vibe-physics-2d` and adds its plugin with a gravity of 30
units a second squared, three times that of the earth, so that a jump is short. One unit is one
tile of 16 pixels. The character is a dynamic body whose rotation is locked. The game sets its
speed to the left and the right from the keys in each frame, and its speed upwards when it
jumps. Whether it stands is a short cast of a box under its feet (`PhysicsWorld::shape_cast`).
Nothing rubs: the colliders have no friction, so the speed is what the keys say.

**Colliders from tiles.** The layer of the ground has `TileColliders` in the scene. The game
turns on the feature `physics-2d` of `vibe-engine`, calls `Game::register_physics_2d`, so that
its scene can name the component, and adds `TileCollidersPlugin`. The engine makes the
outline of the 444 solid tiles into 68 straight pieces, as long as the outline goes straight,
in 42 colliders: one for each line of the grid that has pieces. The character does not catch
on seams between tiles, because a floor or a wall is one piece. `let_player_in` in
`src/level.rs` lets the character in once the tiles of the ground are loaded, the frame after
the engine made their colliders.

**The camera.** The physics moves the body in fixed steps, and the picture shows it between
two steps. The camera reads where the body is drawn (`StepPoses::drawn`) and goes there, so
the character stays on the same pixels of the screen while it runs.

## The pictures

`draw_pictures.py` draws both pictures, pixel by pixel, with Python alone. They belong to the
example. After a change to the script, run it again:

```bash
python3 examples/platformer/draw_pictures.py
```

| Picture | Cells of 16 × 16 pixels |
|---|---|
| `hero.png` | 0 and 1 stand, 2 to 5 run, 6 jumps, 7 falls. The character looks to the right; the game mirrors it to the left |
| `tiles.png` | 0 grass, 1 the end of the grass, 2 dirt, 3 the edge of the dirt, 4 bricks, 5 a crate, 6 and 7 the upper and the lower half of the flag, 8 a tuft, 9 a flower, 10 a bush, 11 a sign, 12 the end of a cloud, 13 its middle. The levels mirror 1, 3 and 12 for the other side (`1x`) |

## Tests

```bash
cargo test -p platformer
```

`tests/play/` plays the game without a window, with recorded keys: the character falls and
lands, runs and jumps onto a platform, cannot jump in the air, and starts again after a fall;
the ground has the colliders that the engine makes from its tiles; the camera sees 30 × 16.875 units in every
window. `picture.rs` walks through the level and draws seven moments on the GPU, at 480 × 270
and in a window of 1920 × 1080. It checks that the window shows each pixel of the view as a
square of 4 × 4, that the character is in view, and that the pixel under its shoes is the top
row of the grass or the bricks; at the start and at the edges, it finds a cloud where it is
drawn at half the speed of the level. It writes the pictures to `target/platformer/`; without a GPU
it is skipped.

## What the engine does not have yet

- A controller for characters in 2D (the `CharacterController` of 3D has no 2D form). The
  example moves its character in its own code.
- Platforms that are solid only from above. The example does without them.
