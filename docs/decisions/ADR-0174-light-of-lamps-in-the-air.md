# ADR-0174: The light of lamps in the fog is summed in a volume, with finer patches close to lamps

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1352 on 2026-12-25 |
| Date | 2026-12-24 |
| Serves | [REQ-RND-094](../requirements/rendering/REQ-RND-094.md), issue #762 |

## Context

The fog of a scene is lit by the sun, the sky and the ambient light in closed form ([ADR-0129](ADR-0129-fog-lit-by-the-sun-and-the-sky.md)). No lamp lights it, and no shadow keeps the sun from it. A street lamp in haze has no cone, and fog in a room is as bright as outside.

The deciding case is a street at night in light haze: spot lamps with shadow maps, seen from eye height, standing and walking. The surface shader binds all 16 sampled textures that the renderer asks a device for, so a new texture does not fit beside the air of the sky ([ADR-0072](ADR-0072-aerial-perspective.md)).

## Options considered

1. **A march along the ray of each pixel**, at half resolution and brought up by depth. Transparent objects, sprites, texts and the sky each need a way of their own.
2. **A volume along the view, with noise and a history** (issue #762 names the talks by Wronski, 2014, and Hillaire, 2015). One read serves every shader. A history lags behind a lamp that goes off and behind a person who walks through a cone, and it needs a second texture.
3. **A volume without a history** (chosen), made still by an integral that is exact where the light changes fast.

The cells of any such volume are too coarse close to a lamp: at 12 m they are 16 cm wide, and the light falls to a quarter within a few centimetres. Against an exact march for each pixel, the largest difference at 12 m was 48 to 69 of 255 for a volume alone, and 11 to 16 with a finer part around the lamp.

## Decision

- **Setting.** The slot `lit_air` of `RenderConfig` is `LitAir::None` (the default) or `LitAir::Volume`. `RenderChoices::lit_air` and the editor's switch "Light in the air" choose it. It works for lit fog in the mode `Exponential`.
- **Volume.** 160 × 90 × 48 cells reach 64 m from the camera. The slices grow with the square of their number. Each cell holds the light that the fog sends to the eye on the way from the eye to the far end of the cell, so a reader needs one filtered read.
- **What it holds.** The light of lamps (rgb), and the way through the fog on which shadows keep the sun away (alpha). The amount of fog, the light of the sky and the light of an open sun stay in closed form. Fog in the open sun is therefore as it was, and nothing is counted twice.
- **The sun's share is turned into light by the reader**, with the phase function of its own ray. Stored as light, its peak around a low sun was interpolated between columns: behind a wall a quarter of the picture went below 0, down to -0.13 in a fog of brightness 20. Now the smallest sum was -0.002, and readers keep their sum at 0 or above.
- **Integral.** On a ray that passes a lamp at the distance `d`, with `t = d tan(a)`, `dt / (d² + t²)` is `da / d`. Samples at equal steps of the angle `a` make the integral of the inverse square exact in each cell. Two samples of the cone, the shadow map of the lamp, the phase function and the fog are enough; cells near a lamp take six. The radius of the lamp is added to `d²`, so a ray through the lamp stays finite.
- **Fog on the way.** The light is weakened from the lamp to the place and from the place to the eye, in closed form with the height falloff.
- **Patches.** Up to 16 lamps have a patch: 64 × 64 × 8 cells around the lamp, with a radius of 0.08 of its distance. A patch covers the same part of the picture and costs the same at every distance. Patch and volume divide the light of the lamp by a smooth weight whose parts add to one.
- **Which lamps.** Lamps are ordered by their light divided by their distance, times how far their patch has come into the picture. The share of a patch grows from 0 with its lead over the first lamp without one, so a lamp that gains or loses a patch does not pop. All patches have the same size in the picture, so the size cannot choose.
- **One texture.** The air of the sky, the volume and the patches are in one 3D texture, `Rgba16Float`. Each part is read between the middles of its own cells, so none reads its neighbour. With the light in the air on, surfaces bind this texture in place of the air of the sky.
- **Readers.** Opaque and transparent surfaces, world text (also text that shines), sprites, the sky and level water.
- **The radius of a lamp** stays in the buffer of lamps while the volume is on. It is cleared otherwise, as before.

## Consequences

Measured on an RTX 2080 SUPER at 2560 × 1440 with GPU timestamps, median of 40 frames, development build:

| View | Pass `lit_air` |
|---|---|
| Street with 3 lamps in view and the sun's shadows | 0.65 ms |
| 13 spot lamps in view, one of them above the camera | 0.98 ms |

- Earlier the same day, with 2 samples in every cell, the pass took 0.34 ms from 3 m below a lamp and 0.16 ms for one lamp with a shade. The patches of 13 lamps took about 0.05 ms together.
- Reading the light adds about 0.1 ms to the opaque pass and 0.02 to 0.03 ms to the sky.
- The aim on an Apple M5 is 1.0 ms, and 1.05 ms with probes. [ADR-0190](ADR-0190-the-light-around-the-air.md) has the times there.
- The texture takes 14.4 MB with the air of the sky and 12.2 MB without. 6.6 MB of it are for the 16 patches. With probes there is one more, of 5.5 MB ([ADR-0190](ADR-0190-the-light-around-the-air.md)).
- Off, there is no pass, texture or pipeline, and the pictures are the same in every byte.
- There is no lag: a lamp that goes off is dark in the same frame.

## Limits

- **A lamp without a shadow map lights the air through walls.** The maps go to the lamps nearest to the camera.
- The other fog modes and unlit fog have no light of lamps in them.
- Lamps light the air up to 64 m from the camera. Beyond the cascades of the sun its fog is unshadowed.
- The first directional light gives the fog its sun. If another one casts the shadows, these are the wrong shadows.
- Without probes, the fog under a roof keeps the light of the sky. With them it has the light of its place ([ADR-0190](ADR-0190-the-light-around-the-air.md)).
- Captures of reflection probes and the objects in the mirror of level water are drawn without the light in the air. The water itself is seen through it.
- Orthographic views have no patches, and lamps after the first 256 have none.
- The shape of a shade comes from the shadow map of the lamp. An object that the lamp leaves out of its map does not cut the light.
- Even haze shows steps of 1 of 255 in dark parts of the picture. These are the steps of an 8-bit picture, not cells. Dither belongs to #1329.
- Shadows in the air of the sky over kilometres are #770.
