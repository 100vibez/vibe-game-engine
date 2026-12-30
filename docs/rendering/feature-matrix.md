# Feature Matrix

Choose a task to find its controls and limits. For a first scene, start with
[Rendering Overview](overview.md). To compare a game built in Rust with a
new editor project, see [Choosing effects](overview.md#choosing-effects).

## How to read it

Each row describes what you can use in a game. Follow the link in the
first column for setup and examples. The [renderer evidence guide](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/status/rendering.md)
links to tests and measurements. The [roadmap](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/roadmap/render-engine.md)
tracks planned work.

## Geometry and visibility

| Task | Use | Limit |
|---|---|---|
| [Draw a model](basics.md#meshes) | Built-in meshes or glTF models | No skinning or morph targets |
| [Draw repeated objects](basics.md#meshes) | Instances with the same mesh and material | The CPU checks the camera frustum. Objects hidden behind other objects can still cost time to draw |
| [Draw far things with fewer triangles](basics.md#levels-of-detail) | Nodes `_LOD0`, `_LOD1` … in one glTF file | You make the coarser levels. All of them are in the memory of the GPU |

## Frame and shading architecture

| Task | Use | Limit |
|---|---|---|
| [Shade surfaces](overview.md#choosing-effects) | Deferred or forward shading | Blended objects use forward shading |
| [Draw to your own texture](basics.md#rendering-into-a-texture-of-your-own) | `SceneRenderer`, including in a window | One scene view per render. Mirrors and portals need additional work |
| [Add an effect](overview.md#order-of-passes) | Insert a game feature at one of three points, or replace ambient occlusion | Features that read normals need a solid surface pass |

## Materials

| Task | Use | Limit |
|---|---|---|
| [Shade a material](materials.md#properties) | Metallic-roughness shading, normal, occlusion and emissive maps | The maps of a [model material](materials.md#materials-of-models) lie in at most two ways on its mesh |
| [Paint a car](materials.md#a-clear-coat) | A clear layer with a highlight and reflections of its own, from the material or from glTF | No normal map, colour or thickness of its own. In forward lighting, reflections on the screen do not reach it |
| [Show holes or glass](materials.md#transparency) | Alpha cut-out, sorted blending or thin glTF transmission | Sorting by centre can give the wrong order for intersecting surfaces. Thin panes do not refract light. |
| [Light leaves from behind](materials.md#leaves-paper-and-cloth-light-through-thin-things) | Light through thin materials of model files, in three levels; cutouts that keep their shape in the distance | A thin material cannot glow or be glass. Its shadow is full, and bounced light does not pass. Not for a `Material` made in code |

## Light sources

| Task | Use | Limit |
|---|---|---|
| [Light a scene](pbr-pipeline.md#lights) | Directional lights in lux, point and spot lights in candela | Up to four directional lights. Overlapping lamp ranges increase shading cost |
| [Make a surface glow](light-units.md#units) | Emissive luminance in cd/m² and [bloom](post-processing.md#bloom) | They light other objects only with `IndirectLight::Probes` |
| [Blur what is out of focus](post-processing.md#depth-of-field) | A `CameraLens` on the camera | Almost no blur in a wide view. Glass is blurred like what is behind it |

## Shadows

| Task | Use | Limit |
|---|---|---|
| [Cast sun shadows](shadows.md#directional-lights) | Cascades and optional [contact shadows](shadows.md#contact-shadows) | One directional light. Contact shadows only see what is on screen |
| [Cast lamp shadows](shadows.md#point-and-spot-lights) | Shared maps for nearby lights | A point light takes six of the 24 maps, a spot light takes one |
| [Tell an object to cast no shadow, or only to cast one](shadows.md#what-casts-a-shadow-and-what-is-seen) | `shadow` of the `Mesh`, or of a node of a model: `casts`, `none` or `only` | What casts none is still seen by contact shadows, ambient occlusion and bounced light. What only casts has no contact shadow |

## Ambient and indirect light

| Task | Use | Limit |
|---|---|---|
| [Darken crevices](post-processing.md#ssao) | Screen-space ambient occlusion | Only visible surfaces contribute |
| [Bounce light](ibl.md#indirect-light) | A grid of probes and denser [probe volumes](ibl.md#volumes-of-probes) for rooms | Moving objects do not block the rays. Volumes align with the world axes |
| [Light the undersides of things outdoors](ibl.md#the-colour-of-the-ground) | `AmbientGround`: one colour of the ground for the light of the sky | One colour for the whole scene, no shadow on the ground. Not read with `IndirectLight::Probes` |

## Reflections

| Task | Use | Limit |
|---|---|---|
| [Reflect a room](ibl.md#reflection-probes) | Place a reflection probe inside its walls | Captures still, solid or cut-out objects and the sky |
| [Reflect moving objects](post-processing.md#ssr) | Screen-space reflections over probes or sky | Rays can miss objects outside the view or behind other surfaces |

## Sky, air and weather

| Task | Use | Limit |
|---|---|---|
| [Light an outdoor scene](ibl.md#the-sky) | A clear atmosphere lit by the sun or a panoramic HDR picture loaded in the background | A sun in a picture casts no shadows |
| [Show distance](overview.md#choosing-effects) | Aerial perspective and optional [fog](post-processing.md#fog) | The air receives no shadows. Aerial perspective requires the procedural sky |
| [Show the cones of lamps](post-processing.md#light-in-the-air) | Light in the air, with exponential fog | Lamps without a shadow map shine through walls |

## World content

Build scenery from [models](basics.md#meshes) and [sprites](sprites.md).
Terrain, water and vegetation need their own art and behaviour.

## Camera and picture

| Task | Use | Limit |
|---|---|---|
| [Frame the scene](basics.md#cameras) | Perspective or orthographic camera | One active camera per view |
| [Expose the camera](light-units.md#exposure) | Manual EV100 or [automatic exposure](post-processing.md#automatic-exposure) | No separate shutter speed or aperture controls |
| [Keep window detail in a dark room](post-processing.md#local-exposure) | Local exposure before [tone mapping](post-processing.md#tone-mapping-and-exposure) | Targets bright regions |

## Edges and resolution

| Task | Use | Limit |
|---|---|---|
| [Smooth edges](post-processing.md#anti-aliasing) | FXAA or temporal anti-aliasing | Temporal smoothing lacks motion vectors for transparent objects |
| [Reduce render size](overview.md#order-of-passes) | `output.scale` below 1 | Scaling follows temporal smoothing. A fixed view needs a scale of 1 |

## Textures and loading

| Task | Use | Limit |
|---|---|---|
| [Reduce texture memory](materials.md#mipmaps-and-compression) | BC7, BC5 or BC4 compression | Textures stay uncompressed on unsupported GPUs |
| [Load during play](basics.md#whether-an-asset-is-loaded) | Background reads, decoding and renderer copies. `AssetBudget` controls time per frame | No memory budget. Headless and scene renderers wait for assets |

## Text

[Text](../systems/text.md) can appear on the screen or in the world.
World text draws after sprites. With a [lens](post-processing.md#depth-of-field), what is nearer is in front.

## 2D

| Task | Use | Limit |
|---|---|---|
| [Draw sprites](sprites.md) | [2D frame](overview.md#a-2d-game), fixed-size pixel art or sprites in a 3D scene | Sprites receive no scene lighting |
| [Animate a sprite](sheets.md) | Named frames and durations in a sheet | Frame lists use the sheet's picture |
| [Build a level](tile-maps.md) | Tile layers that update in blocks | One entity per layer |

## Tools and checking

| Task | Use | Limit |
|---|---|---|
| [Inspect a frame](post-processing.md#debug-views) | Debug views and [pass times](overview.md#times-of-the-passes) | GPU times need timer support and arrive a few frames later |
| [Compare scenes](https://github.com/100vibez/vibe-game-engine/blob/develop/tools/benchmark/src/scenes.rs) | Six generated scenes covering objects, lamps and materials, plus optional Sponza | Supply the model for Sponza |
| [Reload shader files](../requirements/rendering/REQ-RND-074.md) | Set `VIBE_SHADER_SOURCES` to the shader directory before launch | Requires debug assertions. A failed edit leaves the previous shader in use |
| [Capture a picture](basics.md#rendering-without-a-window) | `HeadlessRenderer` | Still requires a GPU adapter |

## Platforms

The desktop renderer uses `wgpu` on Windows, Linux and macOS.
See [Platforms and quality](design.md#platforms-and-quality) for design targets.

## Keeping it up to date

Keep setup instructions on the linked topic pages. Use this matrix to help
readers find the relevant guide and decide whether its limits fit their scene.

## Sources

The [original technique catalogue](https://github.com/100vibez/vibe-game-engine/blob/dc7f532687f6422e025ce667a0ef44f691c1dd52/docs/rendering/feature-matrix.md)
records the earlier comparison and plans. The [rendering survey](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/rendering-survey-2026-12-03.md)
lists the research behind it. [Renderer Design](design.md#how-a-technique-is-chosen)
explains how techniques are selected.
