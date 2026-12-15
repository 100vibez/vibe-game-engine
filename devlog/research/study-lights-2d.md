# Study: Lights in 2D

| Field | Value |
|---|---|
| State | Done as a study of sources and of the code. Nothing was built or measured: section 6 says what the first step measures |
| Started | 2026-12-15, issue #800 |
| Rule | [ADR-0005](../../docs/decisions/ADR-0005-choosing-rendering-techniques.md), decision 9 and example 5 of [ADR-0014](../../docs/decisions/ADR-0014-2d-games.md) |
| Leads to | [ADR-0078](../../docs/decisions/ADR-0078-lights-in-2d.md) (proposed). No requirement yet: section 8 names the ones that the steps need |

## Questions

1. How do lamps in the plane of a 2D game light sprites and tiles?
2. Does a sprite get a normal map, and is it needed?
3. What is ambient light in 2D?
4. Are shadows cast by sprites and tiles in scope now, or later?
5. How does it fit the frame of [ADR-0010](../../docs/decisions/ADR-0010-borders-in-the-renderer.md) and the sprite pass of [ADR-0038](../../docs/decisions/ADR-0038-sprites.md)?
6. What does a 2D game without lights pay? Nothing, ideally.
7. How do lights in 2D relate to the 3D lights that a game mixing both has (example 6 of ADR-0014)?

Example 5 of ADR-0014 asks for: lamps in the plane with a colour, a range and a height above the plane; sprites with a normal map, lit by them; shadows of walls in the plane, and glow; unlit sprites beside lit ones.

## Today

Checked against `develop` at 88f4228d.

- **Sprites are not lit.** `Sprite` (`crates/vibe-renderer/src/sprite/mod.rs`) says "No light of the scene changes it". The shader (`shaders/sprite.wgsl`) multiplies the picture by the colour of the row and applies fog; it reads no light. REQ-RND-044 criterion 1 requires it: "each pixel of the picture is seen with the colour that the file has, whatever lights are in the scene".
- **The sprite pass** (`pass/sprite_pass.rs`, feature `SpritesInWorld` in `pipeline_builder/sprites.rs`) comes after the transparent objects and before the texts in the world. It blends over the lit picture, tests depth and does not write it, and is put into the frame with the first visible sprite (`FrameFeatures::draw_sprites`). A row has 68 bytes: the axes `right` and `down` of a pixel of the picture in the world, the place, the anchor, the rectangle and the colour. Sprites that follow each other with the same picture are one draw call.
- **The row already holds a frame of axes.** `right` and `down` follow the turn, the scale and the mirroring of the entity. A direction of a normal map, given in the axes of the picture, can be turned into the world with them, and mirroring turns it with the picture.
- **The camera's exposure does not reach a sprite.** `CameraExposure` (ADR-0040) is applied to lights, the sky, ambient light and the glow of materials. The sprite shader multiplies by nothing of it: a colour of 1 reaches the picture as 1 at every exposure. Text in the world that shines on its own does multiply by `lighting.exposure` (`fs_shining` in `shaders/surface/text.wgsl`).
- **Lamps.** `PointLight` and `SpotLight` (`light.rs`) have a colour, an intensity in candela (ADR-0040), a range and a switch for shadows. The shader divides by the square of the distance and fades to 0 at the range (`point_light_attenuation` in `shaders/surface/shared.wgsl`). Lamps are sorted into 16 × 9 × 24 blocks of the view on the CPU (`light_clusters.rs`, after Olsson, Billeter and Assarsson 2012). A block is found from view depth and the projection matrix, so it works with an orthographic camera. The lists are made and uploaded in every frame (`extraction/buffers.rs`), whatever the frame draws.
- **Ambient light.** `AmbientLight` is colour × intensity, and `light_of` adds `albedo × ambient` (`shared.wgsl`). An ambient of 1, without a `CameraExposure`, gives a surface its albedo: a white surface shows 1.
- **A lit thing that is not a mesh exists already.** Text in the world can be lit (`fs_lit` in `shaders/surface/text.wgsl`). Its pass builds a `Surface` with the normal of its quad, roughness 1 and no metal, and calls `light_of`, the same function that lights solid objects. Its shader is put together from the files of the chosen versions of the slots (`SurfaceShader::source(SurfaceEntry::Text)`), and it binds the groups of the surface (`surface_groups`). So a lit text gets the sun with its shadow maps, the lamps with theirs, ambient light, the sky and indirect light, as a surface does.
- **Defaults of 3D in every frame.** `build_lighting` (`crates/vibe-engine/src/render/extraction.rs`) adds an ambient of 0.1 when the scene has none, and a sun of π when it has no light at all. ADR-0014 rule 2 says these are defaults for 3D scenes. REQ-RND-043 notes that nothing in a 2D frame reads them yet.
- **Normal maps as textures.** `TextureContent::Normal` keeps red and green, and the shader calculates the third part. Where green points is a setting beside the file (ADR-0026). Each texture has its own sampler (ADR-0035) and its own import settings.
- **No shadows in a plane.** The shadows of lamps are cube and cone maps of solid objects (`local_shadows.rs`). Sprites draw into no shadow map. The border of the slot "Shadows of lamps" is a WGSL function, `lamp_reaches(lamp, world_pos, normal, light_vec)` (`shaders/surface/lamps_*.wgsl`), as ADR-0010 section 4 asks.

## 1. Sources

| Source | Read |
|---|---|
| DesLauriers: [*Shader Lesson 6: Normal Mapping*](https://github.com/mattdesl/lwjgl-basics/wiki/ShaderLesson6), part of a tutorial series for a Java library | The page |
| Lembcke: [*2D Lighting Techniques*](https://www.slembcke.net/blog/2DLightingTechniques/), 2021, updated 2025 | The page. Its first part, about the lighting of shipped engines, is not used |
| Lembcke: [*Super Fast Hard Shadows*](https://www.slembcke.net/blog/SuperFastHardShadows/), 2021 | The page |
| Lembcke: [*Super Fast Soft Shadows*](https://www.slembcke.net/blog/SuperFastSoftShadows/), 2021 | The page, without the derivation of the penumbra |
| DesLauriers: [*2D Pixel Perfect Shadows*](https://github.com/mattdesl/lwjgl-basics/wiki/2D-Pixel-Perfect-Shadows) | The page |
| Patel: [*2D Visibility*](https://www.redblobgames.com/articles/visibility/), 2012, updated 2020 | The page |
| Franzke: [*Dynamic 2D Character Lighting*](https://gamedeveloper.com/programming/dynamic-2d-character-lighting), 2014 | The article |
| Moreira, Coutinho, Chaimowicz: [*Analysis and Compilation of Normal Map Generation Techniques for Pixel Art*](https://ar5iv.labs.arxiv.org/html/2212.09692), 2022 | The paper |
| [Laigter](https://github.com/azagaya/laigter), an open tool (GPL-3.0) that makes normal, parallax, specular and occlusion maps from a sprite | The readme |
| Olsson, Billeter, Assarsson: [*Tiled and Clustered Forward Shading: Supporting Transparency and MSAA*](https://research.chalmers.se/en/publication/161726), SIGGRAPH 2012 | The abstract |
| Olsson, Billeter, Assarsson: [*Clustered Deferred and Forward Shading*](https://research.chalmers.se/en/publication/161725), HPG 2012 | Read for `light_clusters.rs`; the abstract again |
| Quílez: [*Soft Shadows in Raymarched SDFs*](https://iquilezles.org/articles/rmshadows/) | The page |
| Rong, Tan: [*Jump Flooding in GPU with Applications to Voronoi Diagram and Distance Transform*](https://www.comp.nus.edu.sg/~tants/jfa.html), I3D 2006 | The project page, not the paper |
| McGhee: [*Building Real-Time Global Illumination: Radiance Cascades*](https://jason.today/rc) | The page |
| Freeman, Sannikov, Margel: [*Holographic Radiance Cascades for 2D Global Illumination*](https://arxiv.org/abs/2505.02041), 2025 | The abstract |

**Not read:** Sannikov's first paper on radiance cascades: no link to it was found that opened. Nothing of it is used below.

### What they establish

**How lamps light a sprite**

- **The usual model is a point light above the plane, Lambert's law and a falloff.** The direction to the lamp is `(lamp.xy − pixel.xy, lamp.z)`, with the height of the lamp as z; the light is `colour × max(N·L, 0) × falloff`, plus an ambient term, times the colour of the sprite (DesLauriers, lesson 6). A low lamp gives a flat, dramatic light; DesLauriers starts with a height of 0.075 of the screen. Franzke uses the same law with a falloff of 1/d².
- **The falloff in the tutorial is a tuned curve** (`1 / (a + b·d + c·d²)`), and it changes with the resolution of the screen. A falloff in world units, as the engine's lamps have, does not have that defect.
- **Forward or a light picture.** Lembcke compares the ways: lit forward, a low base cost, and in the worst case one draw call for each lamp and object, done one lamp at a time; deferred, a higher base cost, and "does not work with transparency or alpha blending"; a light picture on the screen ("screen space lightmap"), "extremely fast", but it is colour × light, "doesn't work with normal mapping" and is "strictly a 2D effect".
- **Clustered forward shading keeps blending.** Olsson et al. (2012): forward shading "naturally supports both transparency and MSAA", and clustered forward is more than twice as fast as tiled forward. The cost that they name is that each transparent layer pays for the lamps of its block again.
- **A light picture** is cleared to the ambient colour, each lamp is added as a soft disc, and the scene is multiplied by it, or a sprite shader reads it at its pixel. Without more bits than 8, a dark scene cannot be lit above the colours of its pictures (Lembcke, hard shadows).

**Normal maps for sprites**

- **They are made by people or by tools, not taken from the picture.** DesLauriers: they are "typically produced by a program". Moreira et al. compare six ways on pixel art. Only the two that a person paints (the map itself, or four drawings of the sprite lit from four sides) showed the shape that was meant. A filter over the colours "often produces inverted volumes", as drawn shading is read as shape. A height map that a person paints, filtered, gives good results. A model that learns gave weak shapes.
- **An open tool makes them** from the picture with presets (Laigter); the paper above says how far that goes for pixel art.
- **Pixel art clashes with smooth light.** DesLauriers used light in steps for pixel art, because a smooth falloff on blocky sprites looks wrong. Forum answers (not taken as facts) agree on two remedies: compute the light at the centre of each pixel of the art, not of the screen, and cut the light into a few steps.
- **Without a normal map,** Franzke made rough normals from the blurred outline of a character, or tinted it by a gradient from the floor to the ceiling of the place where it stands.

**Shadows in the plane**

| Technique | What it needs | Cost and limits, as their authors give them |
|---|---|---|
| Polygons of light from outlines (Patel) | Walls as segments | On the CPU, once for each lamp. Hard edges. "Not easy to implement robustly" (Lembcke) |
| Shadow quads from segments (Lembcke, hard) | Segments, uploaded once | Each segment is a quad projected away from the lamp, drawn into the alpha of the light picture. Fill rate is the cost; with 1,000 segments and 10 lamps, 10,000 quads |
| The same with soft edges (Lembcke, soft) | Segments, and the size of the lamp | Penumbra from gradients in the shader. No times are given. Overlapping shadows of separate walls are wrong, which he calls subtle |
| A map of distances for each lamp, in polar form (DesLauriers) | The alpha of the sprites that cast | Three passes for each lamp; about 20 lamps on an old GPU before fill rate stops it. Soft edges by a blur |
| A field of distances to the walls, marched from each pixel to each lamp | A distance field of the casters, made with jump flooding in a few passes (Rong and Tan) | One march for each pixel and lamp; soft shadows by the nearest miss, `min(k·h/t)`, "virtually for free" next to the march (Quílez). Leaks at sharp corners |
| Radiance cascades in 2D | Emitting and blocking pixels on the screen | All the light: soft shadows, light that bounces, glowing sprites as lamps. A cost that depends only on the size: 1.85 ms at 512 × 512 and 7.67 ms at 1024 × 1024 on an RTX 3080 laptop (Freeman et al.). Ringing that is still being studied (McGhee) |

- **Every technique in the table works on one plane.** None makes a sprite at one depth cast onto a sprite at another, and none works with a perspective camera seeing the plane at an angle.
- **The shape of the casters is the open question.** Segments have to come from somewhere: the outlines of tiles, the colliders of 2D physics (not built, #633), or an outline that a person draws. Methods on the screen take the alpha of the pictures and need nothing else, and pay in fill rate for each lamp.

## 2. What the code offers

What can be reused, from the code of section "Today":

| Need of example 5 | In the engine | What is missing |
|---|---|---|
| Lamps with colour, range and height | `PointLight` and `SpotLight`; their z is the height | A way to say "height above each sprite" if z is not enough (section 5) |
| Many lamps, each pixel only near ones | Clusters, built for both projections | Nothing |
| A lit quad that blends | Lit text in the world: `Surface` + `light_of` + the surface groups | A version of the sprite shader that does the same |
| Normal map | `TextureContent::Normal`, settings beside the file | A second picture of the sprite with the same cells, and the reading of ADR-0038 for it |
| Ambient light | `AmbientLight`: 1 shows the albedo | No default ambient and sun in a frame without a surface |
| Glow | Bloom, and sprite colours above 1 | Nothing for unlit sprites. For lit ones: a map of their own light (later) |
| Unlit sprites beside lit ones | The sprite pass, as it is | A choice for each sprite |
| Shadows of walls in the plane | The border `lamp_reaches` | A technique: section 5 |

## 3. Candidates

**Where lit sprites are drawn**

| | Candidate |
|---|---|
| A | **Forward, in the sprite pass.** A second pipeline beside the unlit one, as lit text has. Its shader is put together from the chosen versions of the slots, as `SurfaceEntry::Text` is, and reads the lamp lists of the clusters, the ambient light and the sun. Blended as today |
| B | **Surfaces of the deferred path** (ADR-0014 decision 9, option 2). Lit sprites write the G-buffer, cut at an alpha threshold, and the light pass lights them with the solid objects |
| C | **A light picture of the plane** (ADR-0014 decision 9, option 3). A feature draws each lamp as a disc, and later its shadows, into a picture of the screen; lit sprites are multiplied by it at their pixel |

**What lights them**

| | Candidate |
|---|---|
| L1 | The lights that exist: `PointLight`, `SpotLight`, `DirectionalLight`, `AmbientLight`, in the units of ADR-0040 |
| L2 | Light components of their own for 2D, with units of their own |

**Normal maps**

| | Candidate |
|---|---|
| N0 | None. A lit sprite faces the camera |
| N1 | An optional second picture with the same size and cells; without it, as N0 |
| N2 | Made by the engine from the picture |

**Shadows in the plane:** the six techniques of the table in section 1.

## 4. Comparison

Nothing was measured. The comparison is made from the sources and the code, against example 5, example 6 and the rules of ADR-0014 and ADR-0038.

| | A, forward in the sprite pass | B, deferred surfaces | C, light picture |
|---|---|---|---|
| Soft edges and smaller versions (ADR-0038) | Kept: blended as today | Lost: the G-buffer holds one surface for each pixel, so edges are cut at a threshold | Kept |
| Normal maps | Yes, at each pixel | Yes | No, unless the picture keeps a direction too (Lembcke's "light fields": more targets) |
| A frame without a surface (`for_2d`) | Works: the sprite pass is there | Needs the surface slot, which a 2D frame has as "none" | Works |
| Sprites at several depths | Each is lit at its own place | The same | One picture for all depths: a background far behind gets the light of the front |
| Perspective camera, example 6 | Works: same lights, same clusters | Works | Only for a plane that faces the camera |
| Same lights as 3D objects | Yes | Yes | No: a second set of lights, or a copy |
| Sun shadows of 3D objects on sprites | Received, through `light_of` | Received | No |
| Cost with many lamps | Each pixel of each lit layer pays for the lamps of its block. Overlapping layers pay again (Olsson et al.) | Each pixel once | Each lamp once, for its area; layers are free |
| New code | A shader entry and a pipeline; the rest exists | Sprites in the G-buffer, depth written, a second order | A feature, a target, blending of lamps, a new light system |
| Shadows in the plane later | Through `lamp_reaches`, a version of the slot | The same | Natural: drawn into the light picture |

- **B is rejected.** It breaks the blending that ADR-0038 chose, and cannot work in the 2D frame that ADR-0039 made.
- **C is the cheapest with many lamps and overlapping layers,** and the most natural for shadows in the plane. It is a second light system beside the 3D one, it lights all depths alike, and it has no normal maps. It stays a possible later version if a measurement of A shows that layers that overlap many times are too slow.
- **A reuses what lit text already proved.** Its risk is overdraw: a background of three blended layers pays three times for the lamps. A game can leave backgrounds unlit; the measurement of section 6 says how large the risk is.
- **L1 over L2:** with L1 a mixed game has one set of lights, the editor shows lamps it already knows, and nothing new is learned. L2 would duplicate lights, units and their lists.
- **N1 over N0 and N2:** example 5 needs N1; N0 is the case without a map; N2 gives wrong shapes on pixel art (Moreira et al.) and is the work of a tool, not of the renderer.

## 5. Questions that the comparison leaves to the decision

- **The height of a lamp.** With L1 a lamp's height above a sprite is the difference of their z. With layers at different depths (ADR-0014 decision 2), a lamp at z = 1 lights a sprite at z = 0 from 1 above and a background at z = −10 from 11 above: correct as in 3D, but not what every 2D game wants. A second form, "this height above whatever it lights", is a component on the lamp that the shader adds to the z of each sprite. It can come later, if a game needs it.
- **Units.** With L1, a lamp of intensity I at height h gives a white sprite facing it about the luminance I / (π h²) straight below, at a range much longer than h: a few percent less, for the light that the surface reflects as a highlight. To show the colours of the picture there, I is about π h². Ambient light of 1 shows the colours as stored. Unlit sprites stay as they are: their colour is a value of the picture, not a luminance, and `CameraExposure` does not change it (section "Today").
- **Pixel art.** For a picture read with the nearest pixel (ADR-0035), with the camera of ADR-0043, the light can be computed at the centre of each pixel of the art, so that one pixel of the art has one colour. Steps of light are a choice of the game's art and not of the renderer.
- **The defaults of 3D.** A lit sprite in a 2D scene without lights would be lit by the default sun of π from (−0.3, −1, −0.5). In a frame without a surface, these defaults should not be there (ADR-0014 rule 2).
- **Shadows in the plane.** Example 5 asks for them; none of the techniques is chosen here. They need a study with a comparison of their own (ADR-0005): at least the shadow quads of Lembcke, the polar maps of DesLauriers and the march through a distance field, against a reference that casts rays from each pixel to each lamp. Their border is the slot "Shadows of lamps": a version that answers `lamp_reaches` from a 2D field or map. Where the outlines come from (tiles, colliders, drawn) is part of that study.

## 6. Not measured

- **The time of the lit pass,** with N lamps, overlapping layers and the normal map, against the unlit pass, on the RTX 2080 Super and the Apple M5. The first step measures it with the scene of example 5. Proposed as the limit until then: with 32 lamps and the screen covered three times by lit sprites at 1920 × 1080, the lit pass takes at most twice the time of the unlit pass. That is a guess to be confirmed, not a number from a source.
- **What a 2D frame without lit sprites pays.** By construction nothing: no pipeline, no bind group, no change of the row. The count of passes and draw calls (`tools/benchmark/counts.json`) and the pictures of REQ-RND-044 show it.
- **The lamp lists in a 2D frame.** They are made in every frame today. With all sprites near one depth, 24 slices are mostly empty. Whether that matters is measured with the first step.

## 7. Result

The decision is proposed in [ADR-0078](../../docs/decisions/ADR-0078-lights-in-2d.md). In short:

- **Candidate A with L1 and N1.** A sprite can be lit. It is then drawn by a second pipeline of the sprite pass, whose shader is that of surfaces with the sprite's place and normal, as lit text is. The lamps, the sun and the ambient light of the scene light it; a normal map is an optional second picture with the same cells.
- **Shadows in the plane later,** after a study of their own, as a version of the slot "Shadows of lamps".
- **Nothing changes for a game without lit sprites.**

## 8. Steps and the requirements they need

| # | Step | Requirement |
|---|---|---|
| 1 | Lit sprites without a normal map: the choice on the sprite, the lit pipeline, lamps, sun and ambient light; no default lights in a frame without a surface | A new one for lit sprites. REQ-RND-044 criterion 1 becomes "a sprite that is not lit". REQ-RND-043's note on the default lights changes |
| 2 | Normal maps for sprites: the second picture, its cells, turning and mirroring, the smaller versions | A new one, or criteria added to that of step 1 |
| 3 | Light at the centre of each pixel of the art, for pictures read pixel by pixel | A criterion of step 1 or 2 |
| 4 | Lit tile layers, with a normal picture of the tile set | A criterion of the tile map requirement (#630) |
| 5 | The scene of example 5 as a picture test, and the measurement of section 6 | REQ-RND-031 (picture tests); the limit of time in the requirement of step 1 |
| 6 | Study of shadows in the plane, then its decision | A requirement for shadows of walls, after the study |
| Later | A map of the sprite's own light (glow of eyes, windows); maps of shininess; light that bounces in 2D; the height of a lamp above each layer | Each its own |
