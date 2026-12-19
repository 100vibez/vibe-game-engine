# Sponza viewer

The viewer opens the Intel Sponza courtyard at the first saved camera.
Move through the scene and compare lighting effects with the frame time
shown on screen.

Run from the repository root with the [Quick Start prerequisites](../../docs/getting-started/quick-start.md#what-you-need).
Allow about 2 GB of GPU memory. Use Python 3 to download the scene once
per checkout (about 4 GB), or skip the first command if you have a copy prepared
by `scripts/fetch_sponza.py`. For a copy in another folder, set `VIBE_SPONZA`
to the `.gltf` path printed by the script. Keep the generated `.vmeta` files
so the engine reads the normal maps in the correct orientation.

```bash
python3 scripts/fetch_sponza.py
cargo run --release -p sponza-viewer
```

The script installs the scene in `external/sponza/`. The first launch
compresses the textures and caches them in `.vibe/Cache/textures`.

## Controls

| Key | What it does |
|---|---|
| W, A, S, D, E, Q | Move forward, left, back, right, up, down. With Shift three times as fast |
| Arrows, or the mouse while the right button is held | Turn |
| 1 to 6 | Jump to a camera of the file |
| F1 to F8 | Switch an effect off and on. In order, these are sun shadows, contact shadows, ambient occlusion, indirect light, reflections, bloom, automatic exposure, TAA |
| V | Wait for the display, or draw as fast as possible. The text shows the present mode that the window has |
| T | The time of each pass on the CPU and the GPU, of one frame every half second |
| H | Hide the text, except for the credits |

The overlay averages frame rate and frame time over half a second.

## Compare views

To render the six camera views at 1920 × 1080 without a window, run

```bash
cargo run --release -p sponza-viewer -- pictures target/sponza
```

The [benchmark](../../tools/benchmark/README.md) shares the viewer’s
[lighting](src/lib.rs) and [cameras](src/cameras.rs). Keep these settings
fixed when comparing measurements across runs.

## Credits

Sponza 2022, Intel Sample Library: <https://www.intel.com/content/www/us/en/developer/topic-technology/graphics-processing-research/samples.html>. By Frank Meinl and Anton Kaplanyan, commissioned by Frank Meinl, sponsored by Anton Kaplanyan. Reference photos: Katica Putica, Princino.photo, Dubrovnik, Croatia, <https://www.princinophoto.com>.

License: [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/). The license file adds above it: "For personal use and educational use. Limited commercial use for marketing and print purposes." The engine shows the scene with light of its own and with compressed textures. No file of the scene and no picture of it is in this repository.

A publication that uses the scene cites it as its license file asks:

```bibtex
@misc{sponza22,
Author = {Frank Meinl and Anton Kaplanyan},
Year = {2022},
Note = {https://www.intel.com/content/www/us/en/developer/topic-technology/graphics-processing-research/samples.html},
Title = {Intel Sample Library}
}
```
