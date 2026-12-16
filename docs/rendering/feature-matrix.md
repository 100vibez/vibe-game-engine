# Feature Matrix

All features and techniques of a modern rendering engine that we know of, and how far Vibe is with each.

The list was made from the public documentation of shipped engines and from published papers and talks, not from memory. The [sources](#sources) are at the end. It shows **what exists**. Which technique Vibe uses is decided by a study for each topic, as described in the [Renderer Design](design.md#how-a-technique-is-chosen).

Last compared with the code: 2026-12-09.

## How to read it

**Vibe**

| Sign | Meaning |
|---|---|
| ✅&nbsp;Yes | Works in a game. It does not mean that nothing could be better |
| 🟡&nbsp;Partly | Works with a limit that matters, or with an older technique |
| ❌&nbsp;No | Missing, or the code is there and has no effect |

**Techniques** names what is in use today. Names in brackets are papers or products.

**State and plan** says what we have and where the rest is planned. *Step* means the [order of the work](design.md#order-of-the-work). *Study* means that the technique is still open. *Not planned yet* means that nobody has decided for or against it.

## Geometry and visibility

What is drawn, and how it reaches the GPU.

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Models from files | glTF, FBX, USD | ✅&nbsp;Yes | glTF, with its materials, textures and transparency mode. No FBX or USD |
| Frustum culling | Per object on the CPU; per object or cluster on the GPU | ✅&nbsp;Yes | On the CPU, for the camera and each shadow map of the sun. Large meshes are split into parts |
| Occlusion culling | Depth pyramid of the previous frame, then a second round for what became visible | ❌&nbsp;No | Step 9 |
| Instancing | Equal objects in one draw; data of all objects in GPU tables | ✅&nbsp;Yes | Objects with the same mesh and material are drawn together, from one table on the GPU |
| GPU-driven drawing | Culling and draw commands in compute; triangle culling and merging (Geffroy et al. 2020) | ❌&nbsp;No | The table of objects is on the GPU. Culling is on the CPU. Step 9 |
| Levels of detail | Simplified meshes by size on screen; blended change | ❌&nbsp;No | Step 9 |
| Virtualised geometry | Clusters of triangles with continuous detail, and a visibility buffer (Karis et al. 2021) | ❌&nbsp;No | Open question of the study on geometry and shading |
| Mesh shaders | Drawing clusters without a vertex pipeline | ❌&nbsp;No | In `wgpu`, shaders in WGSL work on Vulkan only. Optional later |
| Skinned meshes and morph targets | Skinning in compute, with the previous pose for motion | ❌&nbsp;No | Step 8 |
| Displacement and tessellation | Tessellation; micro-triangles | ❌&nbsp;No | Not planned yet |
| Large worlds | Positions relative to the camera | ❌&nbsp;No | In the design, without a step yet |
| Reversed depth | 1 near and 0 far, for precision | ❌&nbsp;No | Step 4 |

## Frame and shading architecture

How passes work together, and what a game can change.

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Forward shading | With a depth pass first | ✅&nbsp;Yes | For transparent objects, and for all with `Surface::Forward` |
| Frame without 3D objects | Colours as they are stored, for 2D games | ✅&nbsp;Yes | `RenderConfig::for_2d`, [REQ-RND-043](../requirements/rendering/REQ-RND-043.md). For [sprites](sprites.md) |
| Deferred shading | Surface data in textures, light afterwards | ✅&nbsp;Yes | The default for solid objects, [ADR-0006](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/decisions/ADR-0006-light-and-frame.md) |
| Clustered or tiled lights | A list of lights for each block of the view; the shorter of two lists (Geffroy et al. 2020) | ✅&nbsp;Yes | 16×9×24 blocks, sorted on the CPU |
| Render graph | Passes declare what they read and write; memory is shared | 🟡&nbsp;Partly | Passes declare what they read and write by typed handles, and the graph orders them (ADR-0010). Textures of the frame come from a pool, but two textures never share memory |
| Custom passes and effects | Fixed points in the frame where a game adds its own | ✅&nbsp;Yes | At three points: after solid objects, before and after tone mapping. A game also fills the slot of ambient occlusion with its own version (REQ-RND-030) |
| Custom shaders and materials | Shader code or a graph editor | ❌&nbsp;No | Step 6. A graph editor is not planned |
| Several cameras | Split screen, picture in picture | ❌&nbsp;No | Step 5 |
| Rendering to a texture | Mirrors, screens, portals | ❌&nbsp;No | Possible only for a whole scene without a window. Step 5 |
| Orthographic camera | The height of the view; the width follows the window | ✅&nbsp;Yes | [REQ-RND-039](../requirements/rendering/REQ-RND-039.md). Shadows, highlights, reflections, fog and lamps do not depend on how far back it stands ([REQ-RND-058](../requirements/rendering/REQ-RND-058.md)) |
| Asynchronous compute | Compute work next to drawing | ❌&nbsp;No | Not available in `wgpu` |
| Variable rate shading | Fewer shading samples where it is not seen | ❌&nbsp;No | Not examined |

## Materials

How surfaces react to light.

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Metallic-roughness model | GGX with a height-correlated visibility term (Guy and Agopian) | ✅&nbsp;Yes | Within 3% of a path tracer in the test scenes |
| Unlit surfaces |  | ❌&nbsp;No | An emissive material without other light comes close. Step 6 |
| Normal, occlusion and emissive maps |  | ✅&nbsp;Yes | With mipmaps |
| Energy compensation | Gives back the light that rough surfaces lose (Turquin, Fdez-Agüera) | ✅&nbsp;Yes | For lamps and for the sky, with the factor of Turquin |
| Occlusion of reflections | Bent normals, horizon, GTSO | ❌&nbsp;No | Studies on shading and on ambient occlusion |
| Rough diffuse surfaces | Burley, Oren-Nayar with kept energy (EON) | ❌&nbsp;No | Lambert. Study on shading |
| Cut-out surfaces | Alpha test; alpha to coverage; hashed alpha | 🟡&nbsp;Partly | Alpha test, with holes in the shadows. Edges are smooth only with TAA |
| Blended transparency | Sorted; order-independent | 🟡&nbsp;Partly | Sorted by centres |
| Double-sided surfaces |  | ✅&nbsp;Yes | From the materials of models |
| Clear coat | A second layer of reflections | ❌&nbsp;No | Step 6 |
| Anisotropy | Brushed metal | ❌&nbsp;No | Not planned yet |
| Skin and subsurface scattering | Diffusion profiles; pre-integrated | ❌&nbsp;No | Step 6 |
| Cloth | Sheen, fuzz | ❌&nbsp;No | Step 6 |
| Hair | Marschner; Kajiya-Kay | ❌&nbsp;No | Step 6 |
| Eyes | Refraction and caustics in the iris | ❌&nbsp;No | Not planned yet |
| Refraction and transmission | From the picture behind; thin and thick glass | ❌&nbsp;No | Step 11. Study |
| Iridescence | Soap, oil, insect wings | ❌&nbsp;No | Not planned yet |
| Parallax mapping |  | ❌&nbsp;No | Not planned yet |
| Layered and detail materials | Blending of whole materials by mask or height | ❌&nbsp;No | Surface functions, step 6 |
| Vertex colours |  | ❌&nbsp;No | Not planned yet |
| Decals | Projected; clustered; part of the mesh (Geffroy et al. 2020) | ❌&nbsp;No | Step 11 |
| Shared materials | One change reaches all objects | ❌&nbsp;No | Each entity has its own copy. Step 6 |

## Light sources

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Directional, point and spot lights |  | ✅&nbsp;Yes | At most 4 directional lights. Any number of the others, of which few cast shadows |
| Area lights | Rectangles, discs, tubes | ❌&nbsp;No | Step 7. Study |
| Light textures and profiles | Projected pictures (cookies), IES files | ❌&nbsp;No | Not planned yet |
| Physical units | Lux, lumen, candela, colour temperature | ❌&nbsp;No | Step 7. Study on shading |
| Many lights with shadows | Choosing lights by importance and denoising (Narkowicz and Costa 2025, ReSTIR) | ❌&nbsp;No | Open question of the study on casting rays |
| Light layers | Which light reaches which object | ❌&nbsp;No | Not planned yet |

## Shadows

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Cascades for the sun | Stable or fitted cascades, blended | ✅&nbsp;Yes | 1 to 4, for one light |
| Point and spot light shadows | Cube, single or atlas maps, sized by importance | ✅&nbsp;Yes | 24 maps of one size |
| Filtered edges | PCF | ✅&nbsp;Yes |  |
| Edges that soften with distance | PCSS; traced rays in the map | ❌&nbsp;No | Study on the shadows of the sun |
| Contact shadows | Short rays in the depth buffer | ✅&nbsp;Yes | For the sun |
| Maps that are kept | Still objects drawn once, moving ones on top; distant cascades in turns | 🟡&nbsp;Partly | For the sun, with moving objects on top. Not for point and spot lights |
| Virtual shadow maps | Pages that exist where a pixel needs them | ❌&nbsp;No | Candidate in the study on the shadows of the sun |
| Shadows of area lights |  | ❌&nbsp;No | Step 7, with area lights. Study |
| Small shadows from normal and occlusion maps | Micro shadows | ❌&nbsp;No | Not planned yet |
| Ray-traced shadows |  | ❌&nbsp;No | `wgpu` has ray queries on Vulkan, Metal and DirectX 12, as an experiment. Study on casting rays |

## Ambient and indirect light

Light that does not come straight from a light source.

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Light from the sky | Prefiltered cube map and a lookup table (split sum) | ✅&nbsp;Yes | From the built-in gradient or an HDR picture. Walls block it with `indirect_light` |
| Ambient occlusion | GTAO; visibility bitmask | ✅&nbsp;Yes | Visibility bitmask with connected samples, at half resolution. 2 to 6% from a path tracer. See its [study](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-ambient-occlusion.md) |
| Indirect light in screen space | One bounce of what is visible | ❌&nbsp;No | Part of the study on ambient occlusion |
| Baked light maps | Computed on the CPU or GPU, denoised | ❌&nbsp;No | Not planned yet |
| Light probes | Grids, adaptive volumes, updated by ray tracing (DDGI) | 🟡&nbsp;Partly | DDGI, with rays in compute shaders. One grid for the scene, and no volumes that are placed by hand |
| Dynamic global illumination | Caches of light on the screen and in the world; distance fields; voxels (Wright et al. 2022, GI-1.0) | 🟡&nbsp;Partly | The light probes follow lamps that change. Objects that move are not part of the rays. Caches of light on the screen: open question of the study on casting rays |
| Emissive surfaces as light |  | 🟡&nbsp;Partly | With `indirect_light`. Small ones can be missed by the rays |

## Reflections

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Reflections of the sky |  | ✅&nbsp;Yes | From the same sky as the background; the background of the sky without a picture is drawn from a table with more rows near the horizon |
| Reflection probes | With correction for the shape of the room; blended | ❌&nbsp;No | Step 10 |
| Screen-space reflections | Depth pyramid, rays by roughness, denoiser (SSSR) | 🟡&nbsp;Partly | Fixed steps. One ray for four pixels, spread over frames with TAA. No denoiser. Open |
| Planar reflections | Mirrors and floors | ❌&nbsp;No | Follows from several cameras, step 5 |
| Ray-traced reflections |  | ❌&nbsp;No | Study on casting rays |

## Sky, air and weather

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Procedural sky |  | ✅&nbsp;Yes | Built-in gradient with adjustable brightness |
| HDR sky pictures |  | ✅&nbsp;Yes | `.hdr` files, loaded while the frame waits |
| Physical atmosphere | Scattering by air and dust, also over distance | ❌&nbsp;No | Step 10. Study |
| Time of day | Sun from place, date and time | ❌&nbsp;No | Not planned yet |
| Distance and height fog | Height fog integrated along the ray, lit by the sun (Henyey-Greenstein) and the sky; the sky seen through it | ✅&nbsp;Yes | [REQ-RND-077](../requirements/rendering/REQ-RND-077.md), [REQ-RND-078](../requirements/rendering/REQ-RND-078.md); not shadowed |
| Volumetric fog and light | Light and shadow in a 3D grid of the view; local volumes | ❌&nbsp;No | Step 10 |
| Light shafts | In screen space | ❌&nbsp;No | Follows from volumetric light |
| Clouds | Layers; volumetric | ❌&nbsp;No | Not planned yet |

## World content

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Particles | Simulated on the GPU, lit, with collisions, trails | ❌&nbsp;No | Step 11 |
| Terrain | Height fields, layers of materials | ❌&nbsp;No | Step 11 |
| Vegetation | Dense instances, wind, light through leaves | ❌&nbsp;No | Step 11 |
| Water | Waves, foam, caustics, under water | ❌&nbsp;No | Step 11 |
| Hair strands and lines |  | ❌&nbsp;No | Not planned yet |
| Smoke and fire as volumes |  | ❌&nbsp;No | Not planned yet |

## Camera and picture

After the scene is lit.

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Tone mapping | ACES, AgX, filmic, Reinhard | ✅&nbsp;Yes | All four of these |
| Exposure by hand |  | ✅&nbsp;Yes | Not tested |
| Automatic exposure | Histogram, with a mask | ✅&nbsp;Yes | Histogram. No mask |
| Physical camera | Aperture, shutter, sensitivity | ❌&nbsp;No | Step 7. Study on shading |
| Colour grading | Curves and 3D tables | ❌&nbsp;No | In the design, without a step yet |
| Bloom | With lens dirt | 🟡&nbsp;Partly | Threshold, knee, strength and number of blur levels in `Bloom::Glow`. No lens dirt |
| Depth of field | Bokeh shapes | ❌&nbsp;No | Step 11 |
| Motion blur | From motion vectors | ❌&nbsp;No | Step 11 |
| Lens effects | Vignette, chromatic aberration, flares, film grain | ❌&nbsp;No | Not planned yet |
| Local exposure | Brightness of parts of the picture | ❌&nbsp;No | Not planned yet |
| Effects by place | Volumes that change the settings where the camera is | ❌&nbsp;No | Not planned yet |
| HDR displays |  | ❌&nbsp;No | Step 7. Study |
| Dithering against bands |  | ❌&nbsp;No | Not planned yet |

## Edges and resolution

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| FXAA |  | ✅&nbsp;Yes | Four quality levels (`FxaaQuality`) and the thresholds of edges, in `Smoothing::Fast` |
| SMAA |  | ❌&nbsp;No | Not planned yet |
| MSAA |  | ❌&nbsp;No | Not planned yet |
| Temporal anti-aliasing | On HDR, before tone mapping, with the motion of every object | ✅&nbsp;Yes | `vibe-reference motion` compares a moving camera with still pictures. Flicker between frames was measured once, with code that was not kept |
| Motion vectors of objects |  | 🟡&nbsp;Partly | Solid objects. Not transparent ones |
| Temporal upscaling | FSR, DLSS, XeSS | ❌&nbsp;No | Step 8 |
| Lower render resolution |  | ✅&nbsp;Yes | Smaller up to TAA, then scaled to the display with a bilinear filter |
| Resolution that follows the load |  | ❌&nbsp;No | Not planned yet |
| Sharpening | CAS, RCAS | ❌&nbsp;No | With upscaling |

## Textures and loading

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Mipmaps and anisotropic filtering |  | ✅&nbsp;Yes | Created while loading |
| Compressed textures | BC, ASTC, Basis Universal | 🟡&nbsp;Partly | BC7, BC5 and BC4, made once from the source images, with a choice of encoders ([ADR-0008](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/decisions/ADR-0008-compressed-textures.md)). No ASTC, no HDR textures |
| Loading in the background | With a budget per frame | ❌&nbsp;No | The frame waits. Step 6 |
| Texture streaming | By what is visible | ❌&nbsp;No | Step 6 |
| Virtual textures |  | ❌&nbsp;No | Not planned yet |
| Textures by number | One table for all (bindless) | ❌&nbsp;No | Step 6 |
| Compiled shaders that are kept | Against pauses | ❌&nbsp;No | Steps 4 and 6 |

## Text

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Text on the screen | Glyph pictures, outlines, all scripts | ✅&nbsp;Yes | A component, and the debug overlay. ADR-0004, ADR-0019 |
| Text in the world | Distance fields, outlines, lit or shining | ✅&nbsp;Yes | A component. ADR-0004, ADR-0021 |

## 2D

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Sprites | Parts of a sheet, drawn together in one call | ✅&nbsp;Yes | A component, sorted by depth. ADR-0038 |
| Frame lists of sprites | Times for each frame, from a text file | ✅&nbsp;Yes | `SpriteAnimation`, [Sheets and Frame Lists](sheets.md). ADR-0044 |
| Tile maps | Layers of a grid in a file, drawn in blocks that are made again only when a tile changes | ✅&nbsp;Yes | `TileLayer`, [Tile Maps](tile-maps.md). ADR-0081. Animated tiles and a painter in the editor are later steps |

## Tools and checking

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Debug views | Surface data, light parts, overdraw | 🟡&nbsp;Partly | Depth, depth pyramid, overdraw, shadow maps and cascades |
| Times per pass and counters |  | 🟡&nbsp;Partly | Times of every pass on the CPU and the GPU (REQ-RND-014), and counts of every frame, checked in CI (REQ-RND-013). `examples/sponza-viewer` shows the times while it runs. Nothing shows the counts in a window |
| Benchmarks |  | 🟡&nbsp;Partly | `tools/benchmark`: four scenes and Sponza, each with a moving camera, reports that can be compared. Not in CI |
| Reference by path tracing | In the engine or outside | 🟡&nbsp;Partly | `tools/reference` compares twelve scenes with Blender Cycles, also by FLIP, and ambient occlusion alone. A moving camera is measured; flicker between frames is not. REQ-RND-019 |
| Pictures without a window |  | ✅&nbsp;Yes | Used by the picture tests in CI |
| Shaders reloaded while running |  | ❌&nbsp;No | Planned during all steps |

## Platforms

| Feature | Techniques | Vibe | State and plan |
|---|---|---|---|
| Windows, Linux, macOS |  | ✅&nbsp;Yes | Vulkan, DX12 and Metal through `wgpu` |
| Web |  | ❌&nbsp;No | Step 12 |
| Phones |  | ❌&nbsp;No | On the engine roadmap as future |
| Virtual reality |  | ❌&nbsp;No | Not planned yet |
| Consoles |  | ❌&nbsp;No | Not possible with `wgpu` |

## Keeping it up to date

A pull request that adds, changes or removes a rendering feature changes its row here and in the [status page](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/status/rendering.md), which names the test of each working feature. A study that finds a feature or a technique that is missing here adds it, with its source.

## Sources

Feature lists of shipped engines were read on 2026-12-03. They are not listed here.

Papers, talks and open implementations are listed, with what was read of each, in the [rendering survey](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/rendering-survey-2026-12-03.md).

Topics for which no paper was read yet, so that the techniques here are only names from the feature lists: hair, cloth, skin and eyes, refraction, physical sky and clouds, volumetric light, water, terrain, vegetation, particles, depth of field, motion blur, texture streaming, and HDR displays.
