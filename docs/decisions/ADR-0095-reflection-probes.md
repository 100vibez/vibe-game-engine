# ADR-0095: Reflection probes are boxes that draw the scene from their middle, once and when it changes, and smooth surfaces inside them mirror that picture corrected for the box

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-15: the pull request that added this record (#830) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-15 |
| Serves | REQ-RND-060, REQ-RND-061, REQ-RND-062. Issue #763; step 10 of `devlog/roadmap/render-engine.md` |

## Context

Checked on `develop` at 88f4228d:

- **What a smooth surface mirrors.** `light_around` in `surface/indirect_probes.wgsl` takes the mirrored light from the prefiltered sky (`sample_prefiltered`) and multiplies it by how bright the light probes find that side, relative to the sky (`open`). Above a roughness of 0.3 it goes over to the light of the probes (`probes.second`). Without light probes (`indirect_sky_only.wgsl`) it is the sky alone. The brightness indoors is about right; what is seen is not: a polished floor in a closed hall shows a dimmed sky. In the room of the demo (#827) rough floors show white strips along the foot of the walls, where the bright horizon of the sky is mirrored.
- **Reflections on the screen** (`ssr/`, `ssr_resolve.wgsl`) replace that light where a ray hits something in the picture. Where the surface pass put its mirrored light, the resolve pass knows only its brightness (the alpha of the picture, `mirrored_light`) and takes its colour from the prefiltered sky (`ibl_prefilter`). Behind the camera, outside the picture and behind objects nothing is hit.
- **The maps of the sky** (`sky/maps.rs`, `sky_maps.wgsl`) draw a cube map, halve it level by level (`fs_half`) and filter it with GGX for five levels of roughness (`fs_mirrored`, `MIRRORED_LEVELS`), 256 texels per side, Rgba16Float.
- **The surface shader** is joined from one file per slot (`pbr/surface_shader.rs`). Its lamps are found through the clusters of the camera's view (`lamps_near`); the sun's shadow picks the finest cascade that contains a place, from the cascades around the camera; the shadows of lamps are maps of each lamp; the light probes are a grid in the world. The screen-space slots (contact shadows, ambient occlusion, the air) read pictures of the camera.
- **The object table** (`objects.rs`) says in each frame where still objects appeared, disappeared or settled (`still_changes`, `settled`) and whether a surface changed its colour (`surfaces_changed`). `PassResources::light_version` changes with the lights and the sky. The pass of the light probes uses the table and `light_version` to start measuring again. `PassResources::lamp_maps_version` changes when other lamps have a shadow map (#1356). Only the pass of the reflection probes reads it, because the light probes trace their own shadows.
- `docs/rendering/design.md` calls a reflection probe a view, like a shadow cascade. A frame has one camera view; the shadow passes draw the object table from other places with their own shaders.

## Research

Sources read:

- **Lagarde and Zanuttini (2012)**, "Local Image-based Lighting with Parallax-corrected Cubemaps", SIGGRAPH 2012 talk, and the longer write-up by Lagarde, "Image-based Lighting approaches and parallax-corrected cubemap" (2012).
  - *Parallax correction*: the cube map is assumed to be the inside of a box. The reflected ray from the shaded point is intersected with the box (for each axis the farther of the two planes, then the nearest of the three), and the cube map is read in the direction from its place of capture to that point: R' = P + R·t − C.
  - *Influence*: each cube map has a volume with an inner part where it counts fully and a border over which it fades to nothing. Where volumes overlap, the smaller one counts more, and the weights are normalized.
  - *Sizes*: specular cube maps of 64 or 128 per side, 256 or more only for mirrors; their blending used 128 × 128 × 6 with seven levels.
  - *Limits they name*: the correction is exact only for a mirror and for a convex room that the box fits; distant objects and concave rooms are wrong; glossy surfaces stretch the error; popping when the set of cube maps changes.
- **Karis (2013)**, SIGGRAPH course *Physically Based Shading in Theory and Practice*: the split sum. The light of the surroundings is prefiltered with GGX importance sampling under the assumption that the view, the normal and the reflected direction are the same, one level of the map per roughness, and multiplied by a table of the BRDF. The renderer does this already for the sky (`fs_mirrored`, `brdf_lut`), with Křivánek and Colbert (2008) for reading lower levels of the source for unlikely samples.
- **Capturing with the lights in, or relighting.** The published way to keep many probes current under changing light is to capture the surfaces once (a cube of base colour, normal and depth) and to light that cube again when the light changes. The talks that describe it for shipped games (Hobson 2019, a GDC talk on the indirect light of a shipped game) are behind a paywall and were *not* read; the idea is taken as a candidate, not as a measured result.

What the studies agree on, and what we take:

- A hierarchy: reflections on the screen where they hit, local cube maps behind them, the sky last.
- Probes are captured from their middle, corrected for a box, and blended by distance to their border.
- 128 texels per side for glossy surfaces. Mirrors need the screen.

## Options considered

### 1. How a probe is placed

1. **A component** with the half size of an axis-aligned box and the width of its border, placed by the `Transform` of its entity, registered and described like `Skybox`, so that the editor can add it and the scene saves it. The probe is captured from the middle of the box.
2. **Placed by the engine**, from the rooms it finds. No such information exists; the boxes need a person who knows where the walls are.

### 2. What draws the six sides

1. **Draw the scene from the probe** with the surface shader of the frame, without its screen-space slots. Textures, normal maps, lamps, the sun's cascades and the light probes as in the picture. It needs its own camera, a list of objects for each side, a lamp lookup that does not use the camera's clusters, and the cascades that are kept around the camera (a probe far from the camera gets no sun shadow).
2. **Trace rays** through the simplified scene of the light probes (`gi/bvh.rs`). No second view, ready in compute shaders; but a triangle there has one colour for its object, so a mirror shows flat shapes, and it exists only with light probes on.
3. **Capture the surfaces once and light them again** when the light changes. Light changes cost a pass over 6 × 128² texels and no drawing. It needs a cube of surfaces with depth, and a second way to light them, apart from the surface shader, that has to stay equal to it.

### 3. When a probe is drawn

1. **When something changes**: when it appears or its box changes, when still objects appear, disappear or settle, when a surface changes its colour, and when a light or the sky changes. One side per frame, so that no frame gets long, and the filtering in the frame after the sixth side. With light probes, once more two seconds after the last change, when their light has settled.
2. **Always, one side per frame.** Simple and always current; it costs a drawing of the scene in every frame, which the issue rules out.

### 4. Size and format

1. **128 per side, Rgba16Float, five levels** (the levels of the sky map), in one cube array for all probes. 1.05 MB per probe; the capture adds a cube of 128 with all its levels (1.05 MB) and a depth of 128² (64 KB).
2. **256 per side.** 4.2 MB per probe; worth it only for mirrors, which the screen reflects where it can.
3. **Octahedral maps in a 2D array**, for devices without cube arrays. The renderer asks for `wgpu::Limits::default()`, the limits of WebGPU, where cube arrays are part of the core; they are not needed.

### 5. How it is read

1. **In `light_around`**: the boxes around the place, smaller boxes first, each with a weight of 1 inside it that falls to 0 at the width of its border outside it; the mirrored light is the probes' light times their weights, and the rest of the weight takes today's light (sky, dimmed by the light probes). The box can then be the room itself, whose walls and floor lie on its faces and get all of it, and the parallax correction is right for them. Only the mirrored part; the matt part stays with the light probes, which measure it at many more places.
2. **A weight that rises inside the box**, as Lagarde (2012) describes the inner and outer range. The floor and the walls, which lie on the faces of a box that fits the room, would get nothing; a box made larger than the room to cover them corrects the parallax for walls that are not there.
3. **Mix the probes into one cube before the frame**, as Lagarde (2012) does for planar reflectors. Exact only for one plane.

### 6. Screen-space reflections

1. **The resolve pass reads the same probes**, with the depth it already has: it finds what the surface pass added in colour, not only its brightness.
2. **The surface pass hands over the colour** of its mirrored light, in a second target. More memory and bandwidth in every frame, for every pixel.

### 7. The setting

1. **On when a scene has a probe**, as sprites and texts in the world are: the first probe puts the frame together again with the probe pass and a surface shader that reads probes. Without a probe nothing changes.
2. **A slot in `RenderConfig`.** There is one way now; a slot is worth it when a second one (option 2.3) exists.

## Decision

Option 1 for each.

- **The component** `ReflectionProbe { half_size, border }`, in `vibe-renderer`, registered and described in `vibe-scene`. The box is axis-aligned and centred on the entity's position; the entity's scale multiplies the half size, its rotation is not used. At most 16 probes are read; with more, the 16 nearest the camera.
- **The pass** `reflection_probes`, after the light probes and before the surface. It draws each side with the forward surface shader of the frame without its screen-space slots, its lamps all lamps of the scene (an override constant `ALL_LAMPS` of the shared surface shader, false in the frame), only still objects that are solid or have holes, over the sky. The side is drawn into a cube of 128, whose levels are then halved and filtered into the probe's cube of the array, with the code of the sky maps (`cube_filter.wgsl`, split from `sky_maps.wgsl`).
- **Mirrors in the capture** read the probes as they were drawn before. A new probe is drawn twice: the first time its mirrors show the sky, the second time the first drawing. Without this, a smooth floor in the capture shows the bright sky, and its blur spreads it over the foot of the walls in the reflection: the strips that the probes are meant to remove.
- **Reading**: `reflection_probes.wgsl` defines `light_from_reflection_probes`: for each probe that contains the place, the reflected ray is intersected with its box (Lagarde and Zanuttini 2012) and the array is read at the level of the roughness in the direction from the middle to that point. `light_around` of both versions of the indirect light adds it in front of today's mirrored light. A probe is read only after its first capture.
- **The resolve pass of the reflections** binds the probes and the depth, and takes away the colour that the surface added.

## Consequences

- Inside a probe's box a smooth floor mirrors the walls of its room, in their colours and in their place for points on the box. Outside every box nothing changes.
- A scene without a probe draws the same pictures as before: the frame gets no pass, the shader of its surfaces the version without probes.
- The first probe of a scene puts the frame together again once, as the first sprite does.
- Changes of light reach a probe within seven frames, more when several probes wait; the indirect light that the light probes settle into reaches it two seconds after the last change. A new probe is read after seven frames and complete after fourteen.
- Light that changes in every frame (a sun that moves, an exposure that adapts) captures one side in every frame, as long as it changes.
- What a probe cannot show: moving objects, transparent objects, the shadow of the sun where the cascades around the camera do not reach, and anything outside its box in the wrong place. A box that reaches through a wall brings the next room. The editor does not show the boxes yet (a follow-up issue).
- 16 probes cost 16.8 MB, and each lit pixel tests the 16 boxes.
- Cost and memory are limits of REQ-RND-062, measured there: 1.05 MB per probe and 1.11 MB for drawing them; on the M5 at 2560 × 1440, 0.22 ms more in a frame of Sponza that draws no side and 0.05 ms in the room of the demo, and 1.1 ms more in a frame that draws one. Where the probes give all of the mirrored light, the sky is not read for it, which pays for most of their reading.
- The resolve pass of the reflections on the screen reads an empty set of probes in a frame without them: one buffer and one texture more in its first frame, and the same pictures.

## Amendment of 2027-01-02: the scene asks for the size of a side, and the level of quality bounds it (#1415)

Option 4.1 gave every probe 128 texels a side, because mirrors were left to the reflections on the screen. Those show only what the camera sees. What stands behind the camera, such as the bars in front of a lamp over a polished car, comes from the probe alone, and there a bar narrower than 0.7 degrees is there whole or not at all.

**Options**

1. **The level of quality alone sets the size.** Every scene with a probe would pay for it, those with rough surfaces too, which do not show it.
2. **The scene asks, and the level sets the most.** A scene without polished things near the camera pays nothing, and weak hardware is not asked for what it cannot hold.
3. **A size for each probe.** The cubes lie in one array, whose cubes are all alike. Several arrays are more textures for each lit pixel to choose from.
4. **More samples with the multisampling of the GPU.** It smooths the edges of triangles, not the holes in leaves or small highlights, and needs every pipeline of a side a second time.
5. **More samples by a side drawn at twice its size**, each texel the mean of four. The same pipelines; the picture of one side is there once for all probes.

**Decision:** 2 and 5. `ReflectionProbe::texels` is what the scene asks for, 128 without a word. `ProbeDetail` holds the most and whether four samples are taken: 128 with one sample at Low, 256 at Medium, 512 at High and 1,024 at Ultra with four. All probes of a scene get the most that one of them asks for, as they share the array. A scene that asks for nothing is drawn as before at every level, with one sample: its pictures do not change.

**Consequences:** REQ-RND-182 holds the criteria and the measured cost. The array is made again, and its probes drawn again, when the asked size changes. Sixteen probes of 1,024 texels take 1.1 GB, so a scene asks for that with one or two.
