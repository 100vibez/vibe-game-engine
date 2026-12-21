# ADR-0078: A sprite can be lit by the lights of the scene, in the sprite pass, with an optional normal map; shadows in the plane come after a study of their own

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#807) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | No requirement yet: [Order of steps](#order-of-steps) names the ones each step needs. Issue #800 |

## Context

Decision 9 of [ADR-0014](ADR-0014-2d-games.md) left lights in 2D for later, with three options: no light, sprites with a normal map as surfaces of the deferred path, or a light feature of its own for 2D with a picture of the light in the plane. Example 5 of that record asks for a dark level lit by torches: lamps in the plane with a colour, a range and a height above the plane; sprites with a normal map, lit by them; shadows of walls in the plane, and glow; unlit sprites beside lit ones.

The [study](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-lights-2d.md) has the sources, the code of today and the comparison. Nothing was built or measured. What matters from the code on `develop` of 2026-12-15:

- **Sprites are not lit** ([ADR-0038](ADR-0038-sprites.md), REQ-RND-044 criterion 1). The sprite pass blends after the transparent objects, does not write depth, and is in the frame from the first visible sprite on. Its row of 68 bytes holds the axes `right` and `down` of a pixel of the picture in the world, which follow the turn, the scale and the mirroring.
- **Text in the world can already be lit.** Its shader is put together from the chosen versions of the slots (`SurfaceEntry::Text`), builds a `Surface` with the normal of its quad, and calls `light_of`, the function that lights solid objects: sun with its shadow maps, lamps with theirs, ambient light, the sky and indirect light.
- **Lamps are sorted into blocks of the view** (`light_clusters.rs`) for both projections, in every frame.
- **Lights are in physical units** ([ADR-0040](ADR-0040-light-in-physical-units.md)). Ambient light of 1 gives a surface its albedo. `CameraExposure` does not change an unlit sprite.
- **A frame without 3D parts** has `Surface::None` ([ADR-0039](ADR-0039-a-frame-without-3d-objects.md)), and still gets the default sun and ambient light of 3D scenes from `build_lighting`.
- **The border of the slot "Shadows of lamps"** is the WGSL function `lamp_reaches` ([ADR-0010](ADR-0010-borders-in-the-renderer.md), section 4).

## Options considered

### 1. Where lit sprites are drawn

1. **Forward, in the sprite pass.** A second pipeline beside the unlit one. Its shader is the sprite shader with a fragment entry that builds a `Surface` and calls `light_of`, put together from the chosen versions of the slots as lit text is. Lamps come from the lists of the clusters. Sprites stay blended and sorted as ADR-0038 says.
2. **Surfaces of the deferred path** (ADR-0014, decision 9, option 2). Lit sprites write the G-buffer and are lit with the solid objects. The G-buffer holds one surface for each pixel, so soft edges and smaller versions are cut at a threshold, and the sprites have to write depth and leave the order of ADR-0038. A 2D frame has no surface slot to write into.
3. **A light picture of the plane** (ADR-0014, decision 9, option 3). A feature adds each lamp as a disc, and later its shadows, into a picture of the screen; lit sprites are multiplied by it. Each lamp costs once for its area, whatever the number of layers, and shadows in the plane draw naturally into it. But it is one picture for all depths, it has no normal maps without more targets, it does not work for a plane seen at an angle, and it is a second light system beside the one that 3D objects use.

### 2. What lights them

1. **The lights that exist:** `PointLight`, `SpotLight`, `DirectionalLight` and `AmbientLight`, with the units of ADR-0040. A lamp's height above a sprite is the difference of their z.
2. **Light components for 2D,** with a height above the plane and units of their own.

### 3. The height of a lamp

1. **Its z, as in 3D.** A lamp at z = 1 lights a sprite at z = 0 from 1 above, and a background layer at z = −10 from 11 above.
2. **A height above whatever it lights:** a component on the lamp that the shader adds to the z of each lit sprite, so that every layer gets the same light.

### 4. Normal maps

1. **None:** a lit sprite faces the camera, and lamps light it by distance and height alone.
2. **An optional second picture** with the same size and cells as the colour picture, of the kind `TextureContent::Normal`. It is read at the same place with the same rules for the part and the smaller versions (ADR-0038). Its directions are in the axes of the picture and are turned into the world with `right` and `down` of the row, so a mirrored sprite is lit mirrored. Without it, as 1.
3. **Made by the engine from the colours.** Moreira et al. (2022) found that a filter over the colours of pixel art "often produces inverted volumes", and that only maps that a person paints showed the shape meant.

### 5. Pixel art

1. **Light at each pixel of the screen.** One pixel of the art can show several colours under a lamp.
2. **Light at the centre of each pixel of the art,** for pictures that are read pixel by pixel, with the nearest pixel ([ADR-0035](ADR-0035-a-sampler-for-each-texture.md)). One pixel of the art keeps one colour.

### 6. Ambient light and the defaults of 3D

1. **As today:** a scene without lights gets a sun of π and an ambient of 0.1, also in a 2D frame. A lit sprite in a 2D scene without lights is lit by a sun from above and behind.
2. **No default lights in a frame without a surface.** `AmbientLight` is the ambient light of 2D as of 3D: 1 shows the colours as stored, 0 is a dark level. The sky and indirect light reach a lit sprite only in a frame that prepares them.

### 7. Shadows in the plane

1. **Now, with one of the techniques of the study:** shadow quads from segments, polar maps of distances for each lamp, a march through a field of distances, or radiance cascades. None of them was compared with a reference, and they differ in what they need: outlines as segments, or the alpha of the pictures.
2. **After a study of their own** (ADR-0005), as a version of the slot "Shadows of lamps" that answers `lamp_reaches` from a field or map of the plane. Where the outlines come from (tiles, 2D colliders, drawn outlines) is part of that study.

### 8. Where the choice is kept

1. **Fields of `Sprite`:** whether it is lit, and the path of its normal map.
2. **A component of its own** beside `Sprite`, which a tile layer could also carry.

## Decision

The recommendation, for the maintainer to accept or change:

| # | Question | Recommended | Why |
|---|---|---|---|
| 1 | Where | **1, forward in the sprite pass** | Keeps the blending of ADR-0038, works in the 2D frame, and reuses what lit text has proved. Option 3 stays a possible second version if overlapping layers turn out too slow |
| 2 | What lights them | **1, the lights that exist** | One set of lights for 2D, 3D and the mix of example 6; the editor already shows them |
| 3 | Height | **1, its z, first.** 2 when a game needs it | Nothing new; correct where 3D objects are near |
| 4 | Normal maps | **2, optional second picture** | Example 5 needs it; without it a sprite is still lit |
| 5 | Pixel art | **2, at the centre of each pixel of the art** | A pixel of the art stays one square of one colour, as example 1 of ADR-0014 and the camera of [ADR-0043](ADR-0043-pixel-art-camera.md) keep it one square |
| 6 | Ambient | **2, no default lights without a surface** | ADR-0014 rule 2 already says so |
| 7 | Shadows | **2, after a study** | No technique is compared yet, and the source of the outlines is open |
| 8 | Where the choice is kept | **1, fields of `Sprite`** | One component to extract, to show in the editor and to write in a scene. The row does not change: lit and unlit sprites are runs of their own |

What it looks like:

- A sprite with the field `lit` off is drawn as today, and REQ-RND-044 holds for it.
- A lit sprite is a surface with the albedo of its picture times its colour, roughness 1 and no metal, as lit text is. Its normal is that of its quad towards the viewer, or that of its normal map. Its transparency is that of the picture.
- A lit sprite receives the shadows of the sun and of lamps that 3D objects cast. It casts none, as ADR-0038 says.
- A lamp of intensity I at height h gives a white lit sprite facing it about the luminance I / (π h²) straight below, when its range is much longer than h: a few percent less, for the light that the surface reflects as a highlight (`energy.entered` in `calculate_brdf`). To show the colours of the picture there, I is about π h².
- Glow stays as it is: unlit sprites with colours above 1, and bloom. A map of a lit sprite's own light comes later.

## Consequences

- **A 2D game without lit sprites pays nothing.** No pipeline, no bind group, no change of the row or of the unlit shader. The counts of passes and draw calls and the pictures of REQ-RND-044 stay as they are, which the first step checks.
- **A lit sprite pays for the lamps of its block of the view, at each of its pixels,** and again in each layer that lies over it. Backgrounds that need no light can stay unlit. The study proposes a limit to be confirmed by the first measurement.
- **The lamp lists are made in every frame,** as today. A 2D game with lamps and only unlit sprites pays for them, a little.
- **Lit and unlit sprites that alternate at one depth** change the pipeline as often; each change is a draw call.
- **Mixed games (example 6) get one light:** a sprite in a 3D scene is lit by its sun and lamps, and is in their shadows.
- **The height of a lamp depends on the layer.** A game whose layers are far apart in z and want the same light waits for option 3.2.
- **Example 5 is not complete until shadows in the plane are decided.** The record of that study is the next decision of lights in 2D.
- **REQ-RND-044 criterion 1** becomes a criterion of sprites that are not lit.
- **Units differ between an unlit sprite and shining text.** An unlit sprite's colour is not changed by `CameraExposure`; text that shines on its own is. A lit sprite follows the lights, and so the exposure. That difference is not changed here.

## Names

For the maintainer to choose, in `vibe-renderer`:

- On `Sprite`: `lit: bool` and `normal_map: Option<String>`. Other choices: `shaded`; one field `light: SpriteLight` with `Unlit`, `Lit` and `LitWithNormals(path)`; or a component `LitSprite { normal_map }` (option 8.2).
- For the version of the shader: `SurfaceEntry::Sprite`.
- Later, for option 3.2: a component on a lamp such as `HeightAboveSprites { height }`.

## Order of steps

Each step is an issue of its own, with its requirement, and leaves the engine working.

| # | Step | Depends on | Requirement it needs |
|---|---|---|---|
| 1 | **Lit sprites without a normal map.** The field on `Sprite`, the lit pipeline of the sprite pass, lamps, sun and ambient light. No default lights in a frame without a surface. The editor shows the field. The time of the lit pass is measured against the unlit pass | This record | A new requirement for lit sprites, with the limit of time. REQ-RND-044 criterion 1 is narrowed to sprites that are not lit. The note of REQ-RND-043 on the default lights changes |
| 2 | **Normal maps for sprites.** The second picture, its part and smaller versions, turning and mirroring | 1 | Criteria added to the requirement of step 1, or a requirement of its own |
| 3 | **Light at the centre of each pixel of the art,** for pictures read pixel by pixel | 1 | A criterion of the requirement of step 1 |
| 4 | **Lit tile layers,** with a normal picture of the tile set | 1, 2, tile maps (#630) | A criterion of the requirement of tile maps |
| 5 | **The scene of example 5 as a picture test** | 1, 2 | A scene of REQ-RND-031 |
| 6 | **Study of shadows in the plane,** with a reference that casts rays from each pixel to each lamp, and its decision record | 1 | A requirement for shadows of walls, after the record |
| Later | A map of a lit sprite's own light; maps of shininess; the height of a lamp above each layer (option 3.2); light that bounces in 2D; a light picture of the plane (option 1.3) if a measurement asks for it | | Each its own |

## Not decided here

- **The technique of shadows in the plane,** and where the outlines of walls come from.
- **The numbers:** the limit of time of the lit pass is set in the requirement of step 1, from a measurement.
- **Sprites that face the camera in a 3D scene** (#799). A lit one would use the same pipeline with the normal towards the camera.
- **Whether sprites cast shadows** into the shadow maps of 3D lights.
- **Light that sprites give off** as lamps of their own, as radiance cascades in 2D would allow.
