# Reference pictures

Draws the same scene with the engine and with a path tracer (Blender Cycles), and shows how far the engine is from it. REQ-RND-019 says what it has to do, and ADR-0005 why.

## Use

Needs [Blender](https://www.blender.org) 5.2. It is searched in the usual places; set `BLENDER` to its program if it is somewhere else.

```bash
cargo run --release -p vibe-reference              # all scenes
cargo run --release -p vibe-reference -- list      # names and purposes
cargo run --release -p vibe-reference -- sun-metal # some scenes
```

The scenes with Intel Sponza need its glTF version. Set `VIBE_SPONZA` to the path of the `.gltf` file.

The report is `target/reference/report.md`, with a picture for each scene. References are kept in `target/reference/cache` and drawn again only when the scene or the script changes.

## How to read the report

| Column | Meaning |
|---|---|
| Brightness | All light of the engine's picture, as a part of the light of the reference. 100% is right |
| Mean difference | Average difference of a pixel, as a part of the average light |
| Squared error | Difference relative to the light of each pixel, squared. Large for single places that are very wrong |
| Noise of the reference | What is left because the number of paths is limited. A difference of this size says nothing |

Only pixels that objects cover completely count. The pictures show the path tracer, the engine and the difference, from top to bottom. Red is too bright and blue is too dark.

Everything is compared in linear light, before exposure and tone mapping.

## Why the path tracer can be trusted

Each run begins with scenes that can be calculated by hand: the sun and a point light on a matt surface, white surfaces in a white world, and a floor that sees half of the sky. The run stops when Cycles is wrong by more than 0.5%.

Cycles uses the GGX distribution with the light that is reflected more than once between facets. Without that, a white and fully rough metal would give back 32% of the light in place of all of it.

## Where the scenes come from

`src/scenes.rs` describes each scene once. The engine and Cycles draw it from that description, with the same triangles, so there is no second scene file that can become different. The engine draws 16 points for each pixel, because the path tracer averages over the area of a pixel.

## Not there yet

- FLIP, the measure that follows what a person sees
- ambient occlusion and indirect light alone
- scenes for a corner and for thin objects
- moving cameras
