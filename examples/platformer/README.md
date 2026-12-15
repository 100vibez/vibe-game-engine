# Platformer

A small platformer in pixel art: a character runs and jumps over a level of tiles, with
physics in 2D. It is example 1 of [ADR-0014](../../docs/decisions/ADR-0014-2d-games.md), kept
small to learn from.

The level is 96 tiles long and 20 high. On the way to the flag at the far end are platforms of
bricks at three heights, three gaps, stairs of crates up and down, a hill of two steps, and a
bridge of planks between two crates and a platform of bricks. The planks are solid only from
above: the character jumps up through them from the grass, stands on them, and drops through
them.

```bash
cargo run -p platformer
```

Run with the left and right arrows, or A and D. Jump with the space bar, the up arrow or W. Hold
the down arrow or S and jump to drop through the planks; on other ground the same keys jump. A
fall into a gap puts the character back at the start.

## How it is made

| Part | Where | More about it |
|---|---|---|
| The frame: 480 × 270 pixels, shown as large as whole pixels allow: 4 times in a window of 1920 × 1080, 8 times in 3840 × 2160 | `render_config` in `src/lib.rs` | [A view of a fixed size](../../docs/rendering/sprites.md#a-view-of-a-fixed-size) |
| The level: clouds, ground, planks and plants, four layers of a tile map | The scene `assets/level.vscene`, with the tiles in `assets/level/*.vtiles` | [Tile Maps](../../docs/rendering/tile-maps.md), [Scene Format](../../docs/scenes/scene-format.md) |
| The clouds, which go by at half the speed of the level, so they look far away | `Parallax` on the clouds in `assets/level.vscene` | [Layers that follow the camera](../../docs/rendering/sprites.md#layers-that-follow-the-camera) |
| The colliders of the ground, and of the planks, which are solid only from above | `TileColliders` of the engine, on the ground and on the planks in `assets/level.vscene` | [Colliders from tile maps](../../docs/systems/physics.md#colliders-from-tile-maps), [One-way colliders](../../docs/systems/physics.md#one-way-colliders) |
| The character: the engine's character controller, which runs, jumps and drops through the planks, and a sprite that plays `idle`, `run`, `jump` and `fall` | `src/player.rs`, `assets/sprites/hero.vsheet` | [A character in 2D](../../docs/systems/physics.md#a-character-in-2d), [Sheets and Frame Lists](../../docs/rendering/sheets.md) |
| The camera, which follows the character to the edges of the level | `src/camera.rs` | [Pixel art](../../docs/rendering/sprites.md#pixel-art) |
| The pictures | `assets/sprites/*.png`, drawn by `draw_pictures.py` | |

The scene file has the level: the four layers, each at its depth, and the ground and the planks
with `TileColliders` ([Physics in 2D](../../docs/scenes/scene-format.md#physics-in-2d) in the
scene format). The game puts the camera and the character into the world in code: the character comes
only when the ground and the planks have their colliders.

**Physics.** The game depends on `vibe-physics-2d` and adds its plugin with a gravity of 30
units a second squared, three times that of the earth, so that a jump is short. One unit is one
tile of 16 pixels. The character is a box of 10 × 14 pixels, kinematic, moved by the engine's
`CharacterController`, whose sizes are set in tiles: it walks up a step of 4 pixels and follows
the ground down as far, keeps a gap of a sixth of a pixel to what it touches, and a jump lifts
its feet 2.4 tiles, over two. A crate, a whole tile, is jumped onto. In each frame the game sets
`CharacterMotion::walk` from the keys, and `jump` when the key of the jump goes down; with the
down key held it sets `drop` as well, which drops the character through one-way ground and
leaves the jump unused, and does nothing on solid ground, where the jump is made.
`CharacterState::grounded` says whether it stands, and chooses the frames.

**Colliders from tiles.** The layers of the ground and of the planks have `TileColliders` in
the scene, the planks with `one_way`. The game
turns on the feature `physics-2d` of `vibe-engine`, calls `Game::register_physics_2d`, so that
its scene can name the component, and adds `TileCollidersPlugin`. The engine makes the
outline of the 444 solid tiles into 68 straight pieces, as long as the outline goes straight,
in 42 colliders: one for each line of the grid that has pieces. The character does not catch
on seams between tiles, because a floor or a wall is one piece. The three planks are one
collider, their upper edge, with `OneWay`: it holds the character when it is wholly above it,
and lets it through from below. `let_player_in` in `src/level.rs` lets the character in once the
tiles of both layers are loaded, the frame after the engine made their colliders.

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
| `tiles.png` | 0 grass, 1 the end of the grass, 2 dirt, 3 the edge of the dirt, 4 bricks, 5 a crate, 6 and 7 the upper and the lower half of the flag, 8 a tuft, 9 a flower, 10 a bush, 11 a sign, 12 the end of a cloud, 13 its middle, 14 planks. The levels mirror 1, 3 and 12 for the other side (`1x`) |

## Tests

```bash
cargo test -p platformer
```

`tests/play/` plays the game without a window, with recorded keys: the character falls and
lands, walks over the grass at one height, runs and jumps onto a platform, jumps up the crates
onto the hill, cannot jump in the air, and starts again after a fall; it jumps up through the
planks and lands on them, and drops through them with the down key and the jump, which jump on
the grass; the ground and the planks have the colliders that the engine makes from their tiles;
the camera sees 30 × 16.875 units in every window. `picture.rs` walks through the level and
draws eight moments on the GPU, at 480 × 270 and in a window of 1920 × 1080. It checks that the
window shows each pixel of the view as a square of 4 × 4, that the character is in view, and
that the pixel under its shoes is the top row of the grass, the bricks or the planks; at the
start and at the edges, it finds a cloud where it is drawn at half the speed of the level. It
writes the pictures to `target/platformer/`; without a GPU it is skipped.
