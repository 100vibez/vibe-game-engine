# Sponza Viewer

Walks through the base scene of Intel Sponza, the scene that the engine is measured with ([REQ-RND-016](../../docs/requirements/rendering/REQ-RND-016.md)).

## Running

```bash
python3 scripts/fetch_sponza.py         # 4 GB from Intel, once for each checkout
cargo run --release -p sponza-viewer    # walk through it
cargo run --release -p vibe-benchmark -- sponza   # measure it
```

The script puts the scene into `external/sponza/`, where the programs look for it. `VIBE_SPONZA`, with the path of the `.gltf` file, names a copy in another place, for example one that several checkouts share.

Without the scene, the viewer and the benchmark say which command fetches it. The scene needs about 2 GB of memory on the GPU. At the first start the textures are compressed and kept in `.vibe/Cache/textures`.

| Key | What it does |
|---|---|
| W, A, S, D, E, Q | Move forward, left, back, right, up, down. With Shift three times as fast |
| Arrows, or the mouse while the right button is held | Turn |
| 1 to 6 | Jump to a camera of the file |
| F1 to F8 | Switch an effect off and on: sun shadows, contact shadows, ambient occlusion, indirect light, reflections, bloom, automatic exposure, TAA |
| V | Wait for the display, or draw as fast as possible. The text shows the present mode that the window has |
| T | The time of each pass on the CPU and the GPU, of one frame every half second |
| H | Hide the text, except for the credits |

The FPS and the frame time are averages of half a second.

```bash
cargo run --release -p sponza-viewer -- pictures target/sponza
```

draws the view of each camera at 1920×1080 without a window, under the name of the picture that comes with the scene, to compare the two.

## The light and the cameras

The lights of the file have an intensity of 0, so sun, sky and exposure are ours. They are in the library of this example, with the cameras and the path of the benchmark. The viewer and `vibe-benchmark` read them from there; what one of them draws with a value, both do. `vibe-reference` takes only the direction of the sun and the path, and has a sun and a sky of its own. The table with the values and units is at the top of `src/lib.rs`, the cameras are in `src/cameras.rs`.

A change of a value changes the numbers of the benchmark. Measurements from before and after it cannot be compared.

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
