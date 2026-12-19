# Platformer

Choose Start on the title screen and run towards the flag. Jump over
gaps or up through the plank bridge from below. Falling into a gap
returns you to the start. Reaching the flag displays your time.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The [assets](assets/) are included.

```bash
cargo run --release -p platformer
```

## Controls

Select a menu item with Up and Down or W and S. Press Enter or Space to
confirm, or click an item. Esc pauses and resumes the game.

Run with Left and Right or A and D. Jump with Space, Up or W. Hold Down
or S and jump to drop through the planks.

## Explore the game

See [the level](assets/level.vscene), [the game systems](src/lib.rs)
and the manual on [tile maps](../../docs/rendering/tile-maps.md).
Run the tests without a window with `cargo test -p platformer`.

### Regenerate the assets

The included assets are ready to play. To replace them, run the scripts
below from the repository root. Python 3 generates the pixel font, the pictures
and sound effects. Encoding music also requires `ffmpeg` with `libvorbis`.

```bash
python3 examples/platformer/draw_pictures.py
python3 examples/platformer/make_font.py
python3 examples/platformer/make_sounds.py
```

[The synthesizer](synth.py) supplies the sounds and music. Add
`--pictures target/sounds` to the last command to inspect waveforms and spectrograms.
