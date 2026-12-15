# Fallen Stars

A small 2D game in pixel art: a character walks through a meadow and collects the stars that
fell into it. The guide [A Small 2D Game](../../docs/getting-started/a-small-2d-game.md)
explains how its parts fit.

```bash
cargo run -p sprite-game
```

The game starts on a title screen: the meadow and its stars behind it, the camera drifting
slowly around it, and on an opaque card the name of the game, Start and Quit, with a line of
help on a band below. Choose with the up and down arrows or W and S, and press with Enter or
the space bar, or click with the mouse.

In the meadow, walk with the arrow keys or W, A, S and D. Each star is heard when it is taken,
and the score counts them. The last star plays a call and shows "ALL STARS FOUND!" with the
time of the round; after four seconds the title screen comes back, with every star in its
place again.

Esc pauses the game and shows Resume, Restart and Quit to title; Esc again resumes. While the
pause menu is shown, the character, the stars, the time of the round and the systems of the
game stand still, and the picture stays behind the menu, darkened by half. The music goes on,
9 dB lower.

| Key | On a menu | In the meadow |
|---|---|---|
| Up and down arrows, W, S | The button above or below | Walk up or down |
| Left and right arrows, A, D | | Walk left or right |
| Enter, space bar | Press the button | |
| Esc | Resume, in the pause menu | Pause |
| Left mouse button | Press the button under the cursor | |

## How it is made

| Part | Where | More about it |
|---|---|---|
| The frame: 320 × 180 pixels, shown as large as whole pixels allow: 6 times in a window of 1920 × 1080, 12 times in 3840 × 2160 | `render_config` in `src/lib.rs` | [A view of a fixed size](../../docs/rendering/sprites.md#a-view-of-a-fixed-size) |
| The camera, the character, the ground and the score, whose look `src/pixel_look.rs` sets | The scene `assets/meadow.vscene`, with the ground in `assets/meadow.vtiles` | [Scene Format](../../docs/scenes/scene-format.md), [Tile Maps](../../docs/rendering/tile-maps.md) |
| The trees, the bushes and the stars | The map in `src/field.rs`, `src/stars.rs` | [Sprites](../../docs/rendering/sprites.md) |
| The character, and a step at each footfall | `src/hero.rs`, `assets/sprites/hero.vsheet` | [Sheets and Frame Lists](../../docs/rendering/sheets.md) |
| The camera, which follows the character, and drifts around the meadow on the title screen | `src/camera.rs` | |
| What the game does: the title screen, the meadow, the pause, the end after the last star | `Mode` in `src/mode.rs` | |
| The menus: menus of the engine, in a font of pixels, sized to whole pixels of the picture | `src/menus.rs`, `src/pixel_look.rs`, `assets/fonts/pixels.ttf` made by `make_font.py` | [Menus](../../docs/systems/ui.md) |
| The sounds and the music | `src/sound.rs`; `assets/sounds/*.wav` and `assets/music/*.ogg`, made by `make_sounds.py` | [Audio](../../docs/systems/audio.md) |

**Menus.** The title menu and the pause menu are `Menu`s of the engine, which moves the focus
with the arrows, presses with Enter, Space or the mouse, and gives Esc to Resume. They are not
modal: they take only the keys that they use, so the game sees W and S and moves the focus with
them too. The engine draws menus over the picture at the size of the window, so the game sets
every length of their look to whole pixels of the picture: a pixel of the pictures is 6 pixels
of a window of 1920 × 1080, so the letters, 8 pixels of the font high, are drawn at 48 pixels,
the name of the game at 96. The score at the upper left corner of the view is written in the
same font, at the size of the buttons, with a shadow of one pixel, its letters on the pixels of
the pictures. The colours are those of the pictures: the plum of the character's
outline, the greens of the meadow, the gold of a star for the button with the focus. Every
panel is opaque, so nothing of the meadow crosses a button or a letter; behind the pause menu
a dark layer, a menu with an empty label and a panel larger than the screen, covers the picture
by half.

**Pause.** `SpriteAnimation::paused` stops the frames of the character and the stars. The
systems of the game return early unless the meadow is played; the camera and the time stand.

**A new round.** Start, Restart, Quit to title and the end after the last star put every star
back, set the score and the time to zero, and put the character at the start, looking down.

## What the engine does not do yet

The game works around four gaps of the engine. When they are closed, the workarounds go.

| Issue | Gap | What the game does |
|---|---|---|
| #945 | A game cannot ask to end | Quit sets `QuitAsked`; `EndOnQuit`, which only `main` adds, calls `std::process::exit` |
| #946 | Menus are drawn in units of the window, not in the pixels of a view of a fixed size | `src/pixel_look.rs` sets every length to whole pixels of the picture, with a pixel font of its own |
| #947 | No event when the focus of a menu moves, and no group of systems for a game's menu input | `hear_the_focus` watches `MenuState`; the menus are not modal, and W and S move the focus in `Update` |
| #948 | The entity of a sound that has ended is not despawned | Each effect is despawned after 2 s, longer than the longest |

## The font

`make_font.py` writes `assets/fonts/pixels.ttf`, a TrueType font of capitals, digits and some
signs of 5 × 7 pixels, each pixel a square of 128 of its 1024 units. Small letters are drawn as
capitals. It needs only Python:

```bash
python3 examples/sprite-game/make_font.py
```

## The sounds and the music

`make_sounds.py` makes every sound of the game with the small synthesizer in `synth.py`, in the
manner of old consoles: square waves with a duty of 12.5, 25 or 50 %, a triangle wave and noise
from a shift register, each with an envelope, a slide of the pitch, an arpeggio, vibrato and
simple filters. An effect is a list of voices, each a table of these parameters. The music is
notes in patterns played by instruments made of the same voices. The same descriptions always
give the same files.

```bash
python3 examples/sprite-game/make_sounds.py                            # writes the files, prints their levels
python3 examples/sprite-game/make_sounds.py --pictures target/sounds   # also their waveforms and spectrograms
```

| File | What it is | When it plays |
|---|---|---|
| `sounds/step.wav` | A soft brush of dark noise | Each footfall while the character walks |
| `sounds/star.wav` | A chime that climbs the chord of D, with an echo an octave up | A star is taken |
| `sounds/all_stars.wav` | A call up the chord of D to a long D, with twinkles above | The last star is taken |
| `sounds/menu_move.wav` | A soft high tick | The focus moves |
| `sounds/menu_select.wav` | Up a fifth, D to A | A button is pressed |
| `sounds/pause.wav` | Down a fifth, A to D | Esc pauses |
| `music/title.ogg` | A waltz of 16 bars in F major at 84 beats a minute: a music box with an echo, bells on the second and third beat, a bass on the first | The title screen |
| `music/level.ogg` | 16 bars in D major at 100 beats a minute: a soft flute, broken chords, a walking bass, a low thump and a shaker | The meadow |

The effects are WAV files of 22050 samples a second, 16 bits, mono: 106 kB together. The music
is Ogg Vorbis, which `ffmpeg` with `libvorbis` encodes; as WAV the two loops would be 3.2 MB, as
Ogg they are 344 kB. Each loop is a whole number of bars to the sample, and the notes that ring
past its end are added at its start, so it plays on without a gap or a click. Every file peaks
at least 4 dB below full scale. The effects are louder or softer by their use: the music of the
meadow is at about −19 dBFS on average, a star at −17.5, a step at −27.

## Tests

```bash
cargo test -p sprite-game
```

`tests/play.rs` and its modules in `tests/play/` play the game without a window, with recorded
keys. Most tests start in the meadow, without the title screen. In `play.rs` the character
walks to a star and the score rises, the way does not depend on the keys or the rate of the frames, the camera stops at the
edges, and sees 20 × 11.25 units in every window. `menus.rs` starts on the title screen and
goes through the menus with the keys and with the mouse: Start, Quit, the pause with Esc, in
which the character, the camera, the frames of the sprites and the time stand still and the
music is lower, Resume, Restart and Quit to title. `sounds.rs` checks that each act spawns the
source of its sound, that the last star ends the round and the title screen comes back with
every star, that every effect peaks below −1 dBFS and starts and ends at silence, and that the
engine reads each loop of music at its length to the sample. `menu_pictures.rs` draws the title
screen at three moments of the drift and the pause menu in a window of 1920 × 1080, and the
title screen in one of 3840 × 2160; and a frame of play at both sizes, whose score is in the
pixel font on the pixels of the pictures, and the message after the last star. It checks that the panels show only the colours of the
menus, so the meadow does not show through and the letters have no blurred pixels, where the
buttons are and which one is lit, and that outside the pause menu the picture is the meadow
darkened by half. It writes the pictures to `target/sprite-game/`; without a GPU it is
skipped.
