# Fallen Stars

Choose Start on the title screen to collect stars in a meadow. Each star
plays a chime and raises the score. Collect them all to see your time
before the title screen returns.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
The [assets](assets/) are included.

```bash
cargo run --release -p sprite-game
```

## Controls

Select a menu item with Up and Down or W and S. Press Enter or Space to
confirm, or click an item. Esc pauses and resumes the game.

Walk with the arrow keys or W, A, S and D.

## Explore the game

[A Small 2D Game](../../docs/getting-started/a-small-2d-game.md) explains
how the game works. Follow [the scene](assets/meadow.vscene) and
[the game systems](src/lib.rs) in this example.
Run the tests without a window with `cargo test -p sprite-game`.

### Regenerate the assets

The included assets are ready to play. To replace them, run the scripts
below from the repository root. Python 3 generates the pixel font
and sound effects. Encoding music also requires `ffmpeg` with `libvorbis`.

```bash
python3 examples/sprite-game/make_font.py
python3 examples/sprite-game/make_sounds.py
```

[The synthesizer](synth.py) supplies the sounds and music. Add
`--pictures target/sounds` to the last command to inspect waveforms and spectrograms.
