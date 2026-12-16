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

The game starts on a title screen: the level behind it, the camera drifting slowly over it, and
on a dark panel the name of the game, Start and Quit, with a line of help below. Choose with the up and down arrows or W and S, and press with
Enter or the space bar, or click with the mouse.

In the level, run with the left and right arrows, or A and D. Jump with the space bar, the up
arrow or W. Hold the down arrow or S and jump to drop through the planks; on other ground the
same keys jump. A fall into a gap puts the character back at the start. At the flag a fanfare
plays and the time of the run is shown; after four seconds the title screen comes back.

Esc pauses the game and shows Resume, Restart and Quit to title; Esc again resumes. While the
pause menu is shown, the physics, the sprites, the time of the run and the systems of the game
stand still, and the picture stays behind the menu, darkened by half. The music goes on, 9 dB
lower.

| Key | On a menu | In the level |
|---|---|---|
| Up arrow, W | The button above | Jump |
| Down arrow, S | The button below | Held with the jump: drop through the planks |
| Left and right arrows, A, D | | Run |
| Space bar | Press the button | Jump |
| Enter | Press the button | |
| Esc | Resume, in the pause menu | Pause |
| Left mouse button | Press the button under the cursor | |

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
| What the game does: the title screen, the level, the pause, the end at the flag | `Mode` in `src/mode.rs` | |
| The menus and the texts: menus of the engine, in a font of pixels, laid out in the pixels of the view | `src/menus.rs`, `src/pixel_look.rs`, `assets/fonts/pixels.ttf` made by `make_font.py` | [Menus](../../docs/systems/ui.md) |
| The sounds and the music | `src/sound.rs`; `assets/sounds/*.wav` and `assets/music/*.ogg`, made by `make_sounds.py` | [Audio](../../docs/systems/audio.md) |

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

**Menus.** The title menu and the pause menu are `Menu`s of the engine, which moves the focus
with the arrows, presses with Enter, Space or the mouse, and gives Esc to Resume. They are
modal: while one is shown, the game sees no key. W and S move the focus too: a system in the
group `MenuControls` sends them to the menus as `MenuCommand`s before the menus take the keys,
and the sound of a move plays for each `MenuFocusMoved` of the engine. They are laid out in the pixels of the view (`MenuUnits::ViewPixels`), so every
length of their look is in pixels of the pictures: the letters, 8 pixels of the font high, are
drawn at 8 pixels of the view, the name of the game at 24. The engine draws them on whole
pixels of the view and shows them with it, 4 times as large in a window of 1920 × 1080. The
colours are those of the pictures. Every panel is opaque, so nothing of the level crosses a
button or a letter; behind the pause menu a dark layer, a menu with an empty label and a panel
larger than the view, covers the picture by half. Quit asks
the engine to end with `EndRequest`: the frame ends, the window closes and `run` returns.

**Pause.** `PhysicsConfig::paused` stops the physics and the character controller, and
`SpriteAnimation::paused` the frames of the character. The systems of the game return early
unless the level is played.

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

## The font

`make_font.py` writes `assets/fonts/pixels.ttf`, a TrueType font of capitals, digits and some
signs of 5 × 7 pixels, each pixel a square of 128 of its 1024 units. Small letters are drawn as
capitals. It needs only Python:

```bash
python3 examples/platformer/make_font.py
```

## The sounds and the music

`make_sounds.py` makes every sound of the game with the small synthesizer in `synth.py`, in the
manner of old consoles: square waves with a duty of 12.5, 25 or 50 %, a triangle wave and noise
from a shift register, each with an envelope, a slide of the pitch, an arpeggio, vibrato and
simple filters. An effect is a list of voices, each a table of these parameters. The music is
notes in patterns played by instruments made of the same voices. The same descriptions always
give the same files.

```bash
python3 examples/platformer/make_sounds.py                        # writes the files, prints their levels
python3 examples/platformer/make_sounds.py --pictures target/sounds  # also their waveforms and spectrograms
```

| File | What it is | When it plays |
|---|---|---|
| `sounds/jump.wav` | A square wave that slides up | The character leaves the ground |
| `sounds/land.wav` | A low thump and a puff of noise | It comes down |
| `sounds/step.wav` | A soft scuff of noise | Every other footfall of the run |
| `sounds/drop.wav` | A slide down with a hiss | It drops through the planks |
| `sounds/fall.wav` | A fall of three octaves, warbling | It fell into a gap |
| `sounds/flag.wav` | A fanfare in C major | It reached the flag |
| `sounds/menu_move.wav`, `menu_select.wav` | Short blips | The focus moves; a button is pressed |
| `sounds/pause.wav` | Two blips downwards | Esc pauses |
| `music/title.ogg` | 16 bars in G major at 108 beats a minute, a soft lead with an echo over arpeggios | The title screen |
| `music/level.ogg` | 16 bars in C major at 150 beats a minute: lead, chords, bass and drums | The level |

The effects are WAV files of 22050 samples a second, 16 bits, mono: 130 kB together. The music
is Ogg Vorbis, which `ffmpeg` with `libvorbis` encodes; as WAV the two loops would be 2.7 MB, as
Ogg they are 330 kB. Each loop is a whole number of bars to the sample, and the notes that ring
past its end are added at its start, so it plays on without a gap or a click. Every file peaks
at least 3 dB below full scale. The effects are louder or softer by their use: the music of the
level is at about −18 dBFS on average, a jump at −14, a step at −21.

## Tests

```bash
cargo test -p platformer
```

`tests/play/` plays the game without a window, with recorded keys. Most tests start in the
level, without the title screen. `menus.rs` starts on the title screen and goes through the
menus with the keys and with the mouse: Start, Quit, the pause with Esc, in which the character,
the camera, its sprite and the time stand still and the music is lower, Resume, Restart and Quit
to title. `sounds.rs` checks that each act spawns the source of its sound, that the fanfare
ends the level and the title screen comes back, that every effect peaks below −1 dBFS and
starts and ends at silence, and that the engine reads each loop of music at its length to the
sample. `menu_pictures.rs` draws the title screen at three moments of the drift and the pause
menu in a window of 1920 × 1080. It checks that the panels show only the colours of the menus,
so the level does not show through and the letters have no blurred pixels, where the buttons
are and which one is lit, and that outside the pause menu the picture is the level darkened by
half. In the other tests the character falls and lands, walks over the grass at one height,
runs and jumps onto a platform, jumps up the crates onto the hill, cannot jump in the air, and starts again after a fall; it jumps up through the
planks and lands on them, and drops through them with the down key and the jump, which jump on
the grass; the ground and the planks have the colliders that the engine makes from their tiles;
the camera sees 30 × 16.875 units in every window. `picture.rs` walks through the level and
draws eight moments on the GPU, at 480 × 270 and in a window of 1920 × 1080. It checks that the
window shows each pixel of the view as a square of 4 × 4, that the character is in view, and
that the pixel under its shoes is the top row of the grass, the bricks or the planks; at the
start and at the edges, it finds a cloud where it is drawn at half the speed of the level. It
writes the pictures to `target/platformer/`; without a GPU it is skipped.
