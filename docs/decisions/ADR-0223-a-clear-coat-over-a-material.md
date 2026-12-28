# ADR-0223: A clear coat is a second highlight inside the shader of surfaces

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-28 |
| Serves | [REQ-RND-152](../requirements/rendering/REQ-RND-152.md), issue #1515 |
| Rests on | [ADR-0154](ADR-0154-light-through-thin-glass.md) for two pictures in one texture |

## Context

The paint of a car has a smooth clear layer over a rough metallic colour. One highlight cannot show both. glTF describes the layer in `KHR_materials_clearcoat`: an amount, a roughness, pictures for both, and a normal map.

Three things of the engine are full:

- **The G-buffer** takes 32 bytes a pixel, which is all that every device gives to the targets of one pass.
- **The forward shader** reads 16 textures, which is the limit that every device gives.
- **The row of an object** has no free number, and eight shaders declare it.

## Options considered

For the place of the coat in the G-buffer:

1. **In the picture of the reflectance**, whose three channels beside the roughness hold the reflectance of the surface (F0). It follows from the base colour and metallic, which another picture has. No memory; the reflections on the screen read one more picture in a frame with a coat.
2. **A fifth picture.** Refused by devices that give 32 bytes.
3. **Coated things lit as they are drawn, after the others.** Two ways to light a solid thing in one frame.

For the light: one highlight whose roughness is a mix of the two (not two highlights), or a second one with an energy that the first one loses.

## Decision

Option 1, with a second highlight.

**The layer** is no metal, has a refractive index of 1.5 (4 % seen from the front) and the GGX distribution of the engine. Its normal is that of the surface without the normal map. With the amount `c`:

- Each light: `surface · (1 − c·F) + c·F·D·V·(N·L)·light`, with the Fresnel term `F` at the half vector between the light and the eye.
- The surroundings: the sky and the reflection probes are read a second time in the mirror direction of the layer, at its roughness, and weighted with `c` times what the layer reflects of an even sky (the table that the engine has; the reflections on the screen compute it with a formula for this layer alone, within 2.5 % of the light of that table; the formula that they use for every surface is up to 8 % away from it). What comes from under the layer (bounced light, the reflection of the surface, its glow, what is seen through a pane) is lowered by the same part.
- Reflections on the screen serve the layer where a pixel has one, and the surface elsewhere.

**Where it is kept.** The two numbers share the last number of the texture mapping in the row with the mark of a pane, in 255 steps each: the G-buffer keeps eight bits anyway. The picture of the coat goes into green and blue of the texture of the occlusion, which needs red alone, as the picture of glass goes into the alpha of the emission. The two are read at one coordinate, so a picture of the coat that lies on the mesh otherwise than the occlusion is left out (REQ-ASSET-044). A bit in the texture flags says so.

**A slot of the frame**, `clear_coat`, with three versions. The shader files of the version are chosen when the frame is put together, and a frame has "none" until the first material with a coat is in the scene. So a scene without one is drawn by the shaders it had.

## Levels

| Quality | Version | The coat has |
|---|---|---|
| Medium and above | `Layer` | Every light, the sky, the reflection probes, the reflections on the screen |
| Low, written with the GPU of a phone in mind | `SunAndSky` | The sun, the sky and the reflection probes. Lamps light the surface alone, and the reflections on the screen serve it |
| Off | `None` | Nothing: the material is drawn as if it had no coat |

The level follows the way in which the engine names the versions of a slot today. The proposed presets of all features (#1638) would choose it like the others.

## Consequences

- **Cost**, Apple M5, 1920 × 1080, a coat on every pixel: 0.05 to 0.13 ms at the lowest level, with lamps or without; all of the coat 0.09 to 0.10 ms under the sun alone, and 0.38 to 0.47 ms with eight lamps that each reach every pixel. Measured in six runs as the time of all passes of a frame together (`time_of_a_clear_coat_on_every_pixel`): some passes overlap on this GPU, and the time of one alone says nothing. No phone was measured.
- **Beside the path tracer**, whose layer also has a refractive index of 1.5: a white metal under a full coat gives back 99.9 % of the light of an even sky, and metal spheres with coats of roughness 0.05 to 0.8 in the sun have 100.5 % of its light, where the same metal with rising roughness and no coat has 101.7 % (`furnace-coat`, `sun-coat` and `sun-metal` of `tools/reference`).
- **In a frame with a coat, the reflections on the screen compute the reflectance of every pixel** from the base colour, which has eight bits in sRGB. It may differ from that of a frame without a coat by a rounding step.
- **With forward lighting** the G-buffer has no base colour to compute the reflectance from. In a frame with a coat it holds how much of the surroundings the surface reflects to the camera, less what the coat takes, and the reflections on the screen serve the surface under the coat.
- **The first coat of a scene puts the frame together again**, as the first reflection probe does. It stays that way when the last coat goes: a coat that comes and goes would otherwise stop the game each time.
- **The light probes are not read a second time** for the coat. How open the sky is to it is what they found in the mirror direction of the surface under it, which has the normal map.
- **The texture of the two pictures** has the size of the one with more pixels.
- **Two pictures for the amount and the roughness** are not joined. The factors stand alone, and the build says so.
- **Not built:** the normal map of the coat (it needs a 17th texture and two more numbers in the G-buffer), a colour, a thickness, and the darkening of the surface by light that is caught under the layer.
