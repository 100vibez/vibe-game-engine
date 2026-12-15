# Reference pictures

Draws the same scene with the engine and with a path tracer (Blender Cycles), and shows how far the engine is from it. REQ-RND-019 says what it has to do, and ADR-0005 why.

## Use

Needs [Blender](https://www.blender.org) 5.2. It is searched in the usual places; set `BLENDER` to its program if it is somewhere else.

```bash
cargo run --release -p vibe-reference              # all scenes
cargo run --release -p vibe-reference -- list      # names and purposes
cargo run --release -p vibe-reference -- sun-metal # some scenes
cargo run --release -p vibe-reference -- picture sponza-sun shot.raw  # a picture made by another program
cargo run --release -p vibe-reference -- motion sponza-full           # anti-aliasing with a moving camera
cargo run --release -p vibe-reference -- still sun-plastic            # anti-aliasing at rest
cargo run --release -p vibe-reference -- highlights                   # sparkling highlights of normal maps
cargo run --release -p vibe-reference -- highlights candidates        # the same with ways to repair them
cargo run --release -p vibe-reference -- highlights limits            # the limits of REQ-RND-057 on the engine
```

The scenes with Intel Sponza need its glTF version. `python3 scripts/fetch_sponza.py` downloads it from Intel, checks it and unpacks it into `external/sponza/`, where it is found. `VIBE_SPONZA`, with the path of the `.gltf` file, names a copy in another place. The direction of the sun in these scenes and the path of `motion` are those of `examples/sponza-viewer`.

The report is `target/reference/report.html`, with a picture for each scene. `report.md` has the same numbers as text. References are kept in `target/reference/cache` and drawn again only when the scene or the script changes.

`picture` compares a picture of a scene that another program made, with the same formulas and FLIP. The file holds raw 32-bit floats: RGBA, little-endian, rows from the top, at the size of the scene, in linear light. The row of the report is printed, and the picture of the difference is `target/reference/<scene>-picture.png`.

`motion` follows the first part of the path of `vibe-benchmark sponza`, at its speed, and compares every tenth of 120 frames with the same view held still for 64 frames with temporal anti-aliasing. It prints the mean and the worst FLIP of the shown pictures, for TAA and for no anti-aliasing. So it measures what motion takes away. A reference drawn larger and made smaller is not used: it reads finer levels of the textures than a picture at the size of the screen can. Flicker between frames is not measured: each frame is judged alone.

First result, RTX 2080 Super, 960×540:

| Scene | TAA | No anti-aliasing |
|---|---|---|
| `sponza-full` (sky, no indirect light) | 0.0346 (worst 0.0385) | 0.0320 (worst 0.0330) |
| `sponza-sun` | 0.0036 (worst 0.0064) | 0.0040 (worst 0.0066) |

In motion at this speed TAA blurs as much as it removes jagged edges.

`still` compares a still picture with the same view drawn 4×4 larger and averaged in light, before tone mapping. It prints HDR-FLIP for TAA after 64 frames and for no anti-aliasing, against three averages of the 16 samples: a plain one, one with the weights of TAA for the distance from the middle of the pixel, and one that also counts very bright samples less, as TAA does. It is for scenes without textures. The results are in `devlog/research/plan-still-anti-aliasing.md`.

`highlights` draws a panel with a fine normal map under a sun, from close by to far away, and compares one sample for each pixel with up to 128×128. It prints how much light there is, the brightest pixel, FLIP, and how much the picture flickers while the camera moves by one pixel. It needs neither Blender nor a scene. The pictures are in `target/reference/highlights`, and the results in `devlog/research/study-normal-spread.md`. `highlights candidates` draws the same panels on the CPU with the ways that the study compares, and prints which limits each misses. `highlights` draws each panel twice: with the roughness of the material, and with a roughness texture of the same value, which gets the spread of the normal map in its smaller sizes (ADR-0098). `highlights limits` compares the second with the first as "today", and prints which limits of REQ-RND-057 it misses.

## How to read the report

| Column | Meaning |
|---|---|
| Brightness | All light of the engine's picture, as a part of the light of the reference. 100% is right |
| Mean difference | Average difference of a pixel, as a part of the average light |
| FLIP | How different the pictures look to a person who switches between them, from 0 (equal) to 1. The worst of several exposures counts |
| Squared error | Difference relative to the light of each pixel, squared. Large for single places that are very wrong |
| Noise of the reference | What is left because the number of paths is limited. A difference of this size says nothing |

Only pixels that objects cover completely count. The pictures show the path tracer, the engine and the difference, from top to bottom. Red is too bright and blue is too dark.

Everything is compared in linear light, before exposure and tone mapping.

## Why the path tracer can be trusted

Scenes that can be calculated by hand are drawn first: the sun and a point light on a matt surface, white surfaces in a white world, a floor that sees half of the sky, and the occlusion next to a wall. The run stops when Cycles is wrong by more than 0.5%. The result is kept until the script changes.

Cycles uses the GGX distribution with the light that is reflected more than once between facets. Without that, a white and fully rough metal would give back 32% of the light in place of all of it.

## Where the scenes come from

`src/scenes.rs` and `src/scenes/occlusion.rs` describe each scene once. The engine and Cycles draw it from that description, with the same triangles, so there is no second scene file that can become different. The engine draws 16 points for each pixel, because the path tracer averages over the area of a pixel.

The scenes that start with `occlusion` compare ambient occlusion alone: how much of an evenly bright sky reaches a place, when only things within 0.5 m count. `occlusion-unseen` was not used to choose the settings of the engine, and should stay so.

The scenes with a sky switch on `indirect_light` and draw 450 frames first, so that its probes have settled.

## FLIP

`src/flip.rs` is our own version in Rust of [FLIP](https://github.com/NVlabs/flip) by NVIDIA, under its BSD license (`LICENSE-FLIP`). It was checked against version 1.7 of the official program.

## Not there yet

- moving cameras, for flicker and trails
- pictures with reflections in screen space and with temporal anti-aliasing
- indirect light alone

## Compressed textures

```bash
cargo run --release -p vibe-reference -- textures                     # both encoders
cargo run --release -p vibe-reference -- textures block_compression   # one of them
```

Compresses every texture of Sponza with the encoders of the engine, and compares them with the originals. Then it draws Sponza from two places with compressed and with uncompressed textures. The results are compared with the limits of REQ-RND-025, and the command fails when one is missed. Blender is not needed.

Set `VIBE_TEXTURES` to a folder with more images, for example materials of [ambientCG](https://ambientcg.com). The end of a name says what an image holds: `_Color.png`, `_NormalGL.png` or `_Roughness.png`. The report is `target/reference/textures.md`.
