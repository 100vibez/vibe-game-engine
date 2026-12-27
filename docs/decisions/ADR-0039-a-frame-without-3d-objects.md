# ADR-0039: A frame without 3D objects starts with a background colour

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#678) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-RND-043. Issue #654 |

## Context

ADR-0014 (decision 4, rule 2) asks for a frame in which every slot of 3D is "none", and in which a colour of a texture reaches the screen as it is stored. All slots had such a version, except the surface. Its first pass also cleared the depth, and the sky, which belongs to the surface, cleared the picture and filled it.

So these have to be decided: what clears both when there is no surface, where the colour behind everything is set and in which form, what a game writes to get such a frame, and what happens to settings that need a surface.

## Options considered

### What clears the picture and the depth

1. **A pass that only clears.** One more feature, in the place of the surface. Every feature after it finds what it finds today.
2. **The first pass that draws clears.** It saves a pass. But each feature would have to know whether it is the first, and a feature of a game as well, and a frame in which nothing is drawn has no such pass.

### Where the colour is

1. **A field of `RenderConfig` beside `surface`.** It has an effect with one version of the surface only. A game changes it by itself.
2. **Inside the version: `Surface::None { background }`.** It cannot be set without effect. But "none" is then the only one that holds something, every place that asks for "no surface" has to take it apart, and the colour is lost when the surface is changed and changed back.
3. **A component or a resource of the world**, as the sky is. A scene file could then have it. It needs a name in the scene format and an answer to what it means beside a sky. It can be added later, and no scene needs it yet.

### The form of the colour

1. **Three numbers from 0 to 1, linear**, as the colours of materials, lights, fog and texts are. A game then has to convert the colour that it sees in its drawing program, and rounding decides whether the bytes come back.
2. **Three numbers from 0 to 1, as stored.** The same type as the linear colours, with another meaning. Nobody would notice the mistake until the colour looks wrong.
3. **Three bytes, as stored.** What a picture file has and a colour picker shows. Every value is valid and can come back exactly, and the type cannot be confused with a linear colour.

### Settings that need a surface

Ambient occlusion and reflections read normals and roughness, which only a surface makes. Contact shadows are cast by what is in the depth, where nothing is now. They can be ignored, or refused. A setting that is ignored in silence is against criterion 8 of REQ-RND-029.

## Decision

Option 1 for the pass, 1 for the place, 3 for the form, and refusing.

- **`Surface::None`**: no solid objects and no sky. One pass, `background`, clears the picture to the colour and the depth to "nothing there". It has no shader and no pipeline.
- **`RenderConfig::background`**: red, green and blue, `[u8; 3]`, sRGB. Black at first.
- **`RenderConfig::for_2d()`**: the default frame with `Surface::None`, `Transparent::None` and `Tonemapping::None`.
- **`ConfigError::NeedsSurface`** names the setting and what to choose in its place. `RenderConfig::validate` gives it for `occlusion`, `contact_shadows` and `reflections`.
- **Normals are not made without a surface**, also when a feature of a game asks for them. `FrameBuilder::need` then stops the frame with the name of the pass, as for every other input that is missing.
- **The sky is prepared while a feature reads it** (`FrameFeatures::reads_sky`): the surface, probes, transparent objects and texts in the world. In a frame without them, `PassResources::sky_view` and the fields beside it are `None`.
- **Tone mapping reads the pixel of the picture itself**, not through a filter. The two pictures have the same size, so a filter gives the same pixel as long as it is exact. A driver that calculates it with rounding errors adds a little of the pixel beside it. In the dark, a ten-thousandth of white is already a third of a step of the display.

The public names are for the maintainer to choose: `Surface::None`, `RenderConfig::background`, `RenderConfig::for_2d`, `ConfigError::NeedsSurface` and `FrameFeatures::reads_sky`.

### What keeps a colour exact

The lit picture has 16-bit floats. Two values of a picture file that follow each other are at least 0.0003 apart in linear light, and a 16-bit float is at least nine times as fine everywhere between 0 and 1. The display format, or the tone mapping for a format that does not do it, encodes with the same curve. The configuration for 2D games has no dither; a project has it unless it says `"dithering": "Off"` ([ADR-0188](ADR-0188-noise-before-the-rounding.md)), and that holds for a 2D project with a render settings file too. Without dither no value is lost, which the tests show for all 256.

## Consequences

- A 2D game has two passes before it draws anything, and one of them is the tone mapping that every frame has.
- A change of `background` while the game runs puts the frame together again, as every change of the configuration does. The passes are kept. A game that fades its background in every frame pays for that; if one does, the colour can become a value that the pass reads.
- With temporal smoothing, what is drawn over the background has the motion of the camera only, unless it writes its own, as texts in the world do. That is so for transparent objects in every frame.
- A game that adds bloom, a curve or a smoothing to the 2D frame chooses to change its colours.

## Not decided here

- Sprites (#628), and a fixed render size (#629).
- A background that a scene file sets.
