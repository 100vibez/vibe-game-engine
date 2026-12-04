# Feature Matrix

All features and techniques of a modern rendering engine that we know of, and how far Vibe is with each.

The list was made from the public documentation of five engines and from published papers and talks, not from memory. The [sources](#sources) are at the end. It shows **what exists**. Which technique Vibe uses is decided by a study for each topic, as described in the [Renderer Design](design.md#how-a-technique-is-chosen).

Last compared with the code: 2026-12-04.

## How to read it

**Vibe**

| Sign | Meaning |
|---|---|
| ✅&nbsp;Yes | Works in a game. It does not mean that nothing could be better |
| 🟡&nbsp;Partly | Works with a limit that matters, or with an older technique |
| ❌&nbsp;No | Missing, or the code is there and has no effect |

**Techniques** names what is in use today. Names in brackets are engines, papers or products.

**Found in** shows which of the five engines name the feature on the pages that were read:

| Letter | Engine |
|---|---|
| U | Unreal Engine 5.9 |
| H | Unity, High Definition Render Pipeline 17 |
| G | Godot 4 |
| O | O3DE (Atom) |
| B | Bevy |

A missing letter does not mean that the engine cannot do it. Only the feature lists were read, not all of the documentation.

**State and plan** says what we have and where the rest is planned. *Step* means the [order of the work](design.md#order-of-the-work). *Study* means that the technique is still open. *Not planned yet* means that nobody has decided for or against it.

## Geometry and visibility

What is drawn, and how it reaches the GPU.

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Models from files | glTF, FBX, USD | B | ✅&nbsp;Yes | glTF, with its materials, textures and transparency mode. No FBX or USD |
| Frustum culling | Per object on the CPU; per object or cluster on the GPU | U | ✅&nbsp;Yes | On the CPU, for the camera and each shadow map of the sun. Large meshes are split into parts |
| Occlusion culling | Depth pyramid of the previous frame, then a second round for what became visible | U O B | ❌&nbsp;No | Step 9 |
| Instancing | Equal objects in one draw; data of all objects in GPU tables | B | ✅&nbsp;Yes | Objects with the same mesh and material are drawn together, from one table on the GPU |
| GPU-driven drawing | Culling and draw commands in compute; triangle culling and merging (Doom Eternal) |  | ❌&nbsp;No | The table of objects is on the GPU. A first version of the culling is in the code and not connected. Step 9 |
| Levels of detail | Simplified meshes by size on screen; blended change | U B | ❌&nbsp;No | Step 9 |
| Virtualised geometry | Clusters of triangles with continuous detail, and a visibility buffer (Nanite) | U B | ❌&nbsp;No | Open question of the study on geometry and shading |
| Mesh shaders | Drawing clusters without a vertex pipeline | B | ❌&nbsp;No | In `wgpu`, shaders in WGSL work on Vulkan only. Optional later |
| Skinned meshes and morph targets | Skinning in compute, with the previous pose for motion | U B | ❌&nbsp;No | Step 8 |
| Displacement and tessellation | Tessellation; micro-triangles | H | ❌&nbsp;No | Not planned yet |
| Large worlds | Positions relative to the camera | U H | ❌&nbsp;No | In the design, without a step yet |
| Reversed depth | 1 near and 0 far, for precision |  | ❌&nbsp;No | Step 4 |

## Frame and shading architecture

How passes work together, and what a game can change.

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Forward shading | With a depth pass first | U G O B | ✅&nbsp;Yes | For transparent objects, and for all with `PipelineTemplate::ForwardPlus` |
| Deferred shading | Surface data in textures, light afterwards | U O B | ✅&nbsp;Yes | The default for solid objects, [ADR-0006](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/decisions/ADR-0006-light-and-frame.md) (proposed) |
| Clustered or tiled lights | A list of lights for each block of the view; the shorter of two lists (Doom Eternal) | G O | ✅&nbsp;Yes | 16×9×24 blocks, sorted on the CPU |
| Render graph | Passes declare what they read and write; memory is shared | U | 🟡&nbsp;Partly | Orders passes. Resources are found by name, and memory is not shared. Step 5 |
| Custom passes and effects | Fixed points in the frame where a game adds its own | U H B | ❌&nbsp;No | Step 5 |
| Custom shaders and materials | Shader code or a graph editor | U H G O B | ❌&nbsp;No | Step 6. A graph editor is not planned |
| Several cameras | Split screen, picture in picture | H B | ❌&nbsp;No | Step 5 |
| Rendering to a texture | Mirrors, screens, portals | H B | ❌&nbsp;No | Possible only for a whole scene without a window. Step 5 |
| Orthographic camera |  | U G B | 🟡&nbsp;Partly | Implemented, without a picture test |
| Asynchronous compute | Compute work next to drawing | U | ❌&nbsp;No | Not available in `wgpu` |
| Variable rate shading | Fewer shading samples where it is not seen | G | ❌&nbsp;No | Not examined |

## Materials

How surfaces react to light.

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Metallic-roughness model | GGX with a height-correlated visibility term (Filament) | U H G O B | ✅&nbsp;Yes | Within 3% of a path tracer in the test scenes |
| Unlit surfaces |  | U H | ❌&nbsp;No | An emissive material without other light comes close. Step 6 |
| Normal, occlusion and emissive maps |  | H G | ✅&nbsp;Yes | With mipmaps |
| Energy compensation | Gives back the light that rough surfaces lose (Turquin, Fdez-Agüera) |  | ✅&nbsp;Yes | For lamps and for the sky, with the factor of Turquin |
| Occlusion of reflections | Bent normals, horizon, GTSO | H G | ❌&nbsp;No | Studies on shading and on ambient occlusion |
| Rough diffuse surfaces | Burley, Oren-Nayar with kept energy (EON) | G | ❌&nbsp;No | Lambert. Study on shading |
| Cut-out surfaces | Alpha test; alpha to coverage; hashed alpha | G B | 🟡&nbsp;Partly | Alpha test, with holes in the shadows. Edges are smooth only with TAA |
| Blended transparency | Sorted; order-independent | U H G B | 🟡&nbsp;Partly | Sorted by centres |
| Double-sided surfaces |  | U | ✅&nbsp;Yes | From the materials of models |
| Clear coat | A second layer of reflections | U H B | ❌&nbsp;No | Step 6 |
| Anisotropy | Brushed metal | H B | ❌&nbsp;No | Not planned yet |
| Skin and subsurface scattering | Diffusion profiles; pre-integrated | U H G O | ❌&nbsp;No | Step 6 |
| Cloth | Sheen, fuzz | U H | ❌&nbsp;No | Step 6 |
| Hair | Marschner; Kajiya-Kay | U H | ❌&nbsp;No | Step 6 |
| Eyes | Refraction and caustics in the iris | U H | ❌&nbsp;No | Not planned yet |
| Refraction and transmission | From the picture behind; thin and thick glass | U H G B | ❌&nbsp;No | Step 11. Study |
| Iridescence | Soap, oil, insect wings | H | ❌&nbsp;No | Not planned yet |
| Parallax mapping |  | U G B | ❌&nbsp;No | Not planned yet |
| Layered and detail materials | Blending of whole materials by mask or height | H G | ❌&nbsp;No | Surface functions, step 6 |
| Vertex colours |  | B | ❌&nbsp;No | Not planned yet |
| Decals | Projected; clustered; part of the mesh (Doom Eternal) | U H G O B | ❌&nbsp;No | Step 11 |
| Shared materials | One change reaches all objects |  | ❌&nbsp;No | Each entity has its own copy. Step 6 |

## Light sources

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Directional, point and spot lights |  | U H G O B | ✅&nbsp;Yes | At most 4 directional lights. Any number of the others, of which few cast shadows |
| Area lights | Rectangles, discs, tubes | U H G O B | ❌&nbsp;No | Step 7. Study |
| Light textures and profiles | Projected pictures (cookies), IES files | U H G B | ❌&nbsp;No | Not planned yet |
| Physical units | Lux, lumen, candela, colour temperature | H | ❌&nbsp;No | Step 7. Study on shading |
| Many lights with shadows | Choosing lights by importance and denoising (MegaLights, ReSTIR) | U | ❌&nbsp;No | Open question of the study on casting rays |
| Light layers | Which light reaches which object | H | ❌&nbsp;No | Not planned yet |

## Shadows

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Cascades for the sun | Stable or fitted cascades, blended | H G | ✅&nbsp;Yes | 1 to 4, for one light |
| Point and spot light shadows | Cube, single or atlas maps, sized by importance | U H G | ✅&nbsp;Yes | 24 maps of one size |
| Filtered edges | PCF | H | ✅&nbsp;Yes |  |
| Edges that soften with distance | PCSS; traced rays in the map | U H G B | ❌&nbsp;No | Study on the shadows of the sun |
| Contact shadows | Short rays in the depth buffer | U H G B | ✅&nbsp;Yes | For the sun |
| Maps that are kept | Still objects drawn once, moving ones on top; distant cascades in turns | U H | 🟡&nbsp;Partly | For the sun, with moving objects on top. Not for point and spot lights |
| Virtual shadow maps | Pages that exist where a pixel needs them | U | ❌&nbsp;No | Candidate in the study on the shadows of the sun |
| Shadows of area lights |  | U H G | ❌&nbsp;No | Step 7, with area lights. Study |
| Small shadows from normal and occlusion maps | Micro shadows | H | ❌&nbsp;No | Not planned yet |
| Ray-traced shadows |  | U H | ❌&nbsp;No | `wgpu` has ray queries on Vulkan, Metal and DirectX 12, as an experiment. Study on casting rays |

## Ambient and indirect light

Light that does not come straight from a light source.

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Light from the sky | Prefiltered cube map and a lookup table (split sum) | U H G O B | ✅&nbsp;Yes | From the built-in gradient or an HDR picture. Walls block it with `indirect_light` |
| Ambient occlusion | GTAO; visibility bitmask | U H G O B | ✅&nbsp;Yes | Visibility bitmask with connected samples, at half resolution. 2 to 6% from a path tracer. See its [study](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/study-ambient-occlusion.md) |
| Indirect light in screen space | One bounce of what is visible | U H G | ❌&nbsp;No | Part of the study on ambient occlusion |
| Baked light maps | Computed on the CPU or GPU, denoised | U H G B | ❌&nbsp;No | Not planned yet |
| Light probes | Grids, adaptive volumes, updated by ray tracing (DDGI) | U H G O B | 🟡&nbsp;Partly | DDGI, with rays in compute shaders. One grid for the scene, and no volumes that are placed by hand |
| Dynamic global illumination | Caches of light on the screen and in the world; distance fields; voxels (Lumen, GI-1.0) | U H G B | 🟡&nbsp;Partly | The light probes follow lamps that change. Objects that move are not part of the rays. Caches of light on the screen: open question of the study on casting rays |
| Emissive surfaces as light |  | H G | 🟡&nbsp;Partly | With `indirect_light`. Small ones can be missed by the rays |

## Reflections

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Reflections of the sky |  | U H G O B | ✅&nbsp;Yes | From the same sky as the background |
| Reflection probes | With correction for the shape of the room; blended | U H G O B | ❌&nbsp;No | Step 10 |
| Screen-space reflections | Depth pyramid, rays by roughness, denoiser (SSSR) | U H G B | 🟡&nbsp;Partly | Fixed steps. One ray for four pixels, spread over frames with TAA. No denoiser. Open |
| Planar reflections | Mirrors and floors | H B | ❌&nbsp;No | Follows from several cameras, step 5 |
| Ray-traced reflections |  | U H | ❌&nbsp;No | Study on casting rays |

## Sky, air and weather

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Procedural sky |  | H G | ✅&nbsp;Yes | Built-in gradient with adjustable brightness |
| HDR sky pictures |  | U H G O B | ✅&nbsp;Yes | `.hdr` files, loaded while the frame waits |
| Physical atmosphere | Scattering by air and dust, also over distance | U H G O B | ❌&nbsp;No | Step 10. Study |
| Time of day | Sun from place, date and time | U | ❌&nbsp;No | Not planned yet |
| Distance and height fog |  | U H G O B | ✅&nbsp;Yes | Height is not tested |
| Volumetric fog and light | Light and shadow in a 3D grid of the view; local volumes | U H G B | ❌&nbsp;No | Step 10 |
| Light shafts | In screen space | U | ❌&nbsp;No | Follows from volumetric light |
| Clouds | Layers; volumetric | U H | ❌&nbsp;No | Not planned yet |

## World content

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Particles | Simulated on the GPU, lit, with collisions, trails | U H G | ❌&nbsp;No | Step 11 |
| Terrain | Height fields, layers of materials | U H | ❌&nbsp;No | Step 11 |
| Vegetation | Dense instances, wind, light through leaves | U | ❌&nbsp;No | Step 11 |
| Water | Waves, foam, caustics, under water | U H | ❌&nbsp;No | Step 11 |
| Hair strands and lines |  | H B | ❌&nbsp;No | Not planned yet |
| Smoke and fire as volumes |  | U H | ❌&nbsp;No | Not planned yet |

## Camera and picture

After the scene is lit.

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Tone mapping | ACES, AgX, filmic, Reinhard | U H G O B | ✅&nbsp;Yes | All four of these |
| Exposure by hand |  | U H G O | ✅&nbsp;Yes | Not tested |
| Automatic exposure | Histogram, with a mask | U H G O B | ✅&nbsp;Yes | Histogram. No mask |
| Physical camera | Aperture, shutter, sensitivity | U H | ❌&nbsp;No | Step 7. Study on shading |
| Colour grading | Curves and 3D tables | U H G O B | ❌&nbsp;No | Settings exist without effect |
| Bloom | With lens dirt | U H G O B | 🟡&nbsp;Partly | Fixed settings |
| Depth of field | Bokeh shapes | U H G O B | ❌&nbsp;No | Step 11 |
| Motion blur | From motion vectors | U H B | ❌&nbsp;No | Step 11 |
| Lens effects | Vignette, chromatic aberration, flares, film grain | U H O | ❌&nbsp;No | Settings exist without effect |
| Local exposure | Brightness of parts of the picture | U | ❌&nbsp;No | Not planned yet |
| Effects by place | Volumes that change the settings where the camera is | U H O | ❌&nbsp;No | Not planned yet |
| HDR displays |  | H G | ❌&nbsp;No | Step 7. Study |
| Dithering against bands |  | G | ❌&nbsp;No | Not planned yet |

## Edges and resolution

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| FXAA |  | U H G | ✅&nbsp;Yes | One level |
| SMAA |  | H O | ❌&nbsp;No | The setting gives FXAA |
| MSAA |  | U H G O | ❌&nbsp;No | Not planned yet |
| Temporal anti-aliasing | On HDR, before tone mapping, with the motion of every object | U H G O | ✅&nbsp;Yes | Flicker in motion is not measured yet |
| Motion vectors of objects |  | H O | 🟡&nbsp;Partly | Solid objects. Not transparent ones |
| Temporal upscaling | TSR, FSR, DLSS, XeSS | U H G | ❌&nbsp;No | Step 8 |
| Lower render resolution |  | U H G | ✅&nbsp;Yes | Simple scaling |
| Resolution that follows the load |  | H | ❌&nbsp;No | Not planned yet |
| Sharpening | CAS, RCAS | O | ❌&nbsp;No | With upscaling |

## Textures and loading

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Mipmaps and anisotropic filtering |  | G | ✅&nbsp;Yes | Created while loading |
| Compressed textures | BC, ASTC, Basis Universal | G B | 🟡&nbsp;Partly | BC7, BC5 and BC4, made once from the source images, with a choice of encoders ([ADR-0008](https://github.com/100vibez/vibe-game-engine/blob/develop/docs/decisions/ADR-0008-compressed-textures.md)). No ASTC, no HDR textures |
| Loading in the background | With a budget per frame |  | ❌&nbsp;No | The frame waits. Step 6 |
| Texture streaming | By what is visible | U G | ❌&nbsp;No | Step 6 |
| Virtual textures |  | U | ❌&nbsp;No | Not planned yet |
| Textures by number | One table for all (bindless) | B | ❌&nbsp;No | Step 6 |
| Compiled shaders that are kept | Against pauses | U | ❌&nbsp;No | Steps 4 and 6 |

## Text

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Text on the screen | Glyph pictures, outlines, all scripts | G | 🟡&nbsp;Partly | Only the debug overlay. ADR-0004 |
| Text in the world | Distance fields |  | ❌&nbsp;No | ADR-0004, after step 5 |

## Tools and checking

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Debug views | Surface data, light parts, overdraw | U H | 🟡&nbsp;Partly | Depth, depth pyramid, overdraw, shadow maps and cascades |
| Times per pass and counters |  |  | 🟡&nbsp;Partly | The benchmark measures each pass. Nothing is shown while a game runs, and there are no counters. Step 1 |
| Benchmarks |  |  | 🟡&nbsp;Partly | `tools/benchmark`: four scenes, a moving camera, reports that can be compared. Not in CI |
| Reference by path tracing | In the engine or outside | U H | 🟡&nbsp;Partly | `tools/reference` compares twelve scenes with Blender Cycles, also by FLIP, and ambient occlusion alone. Moving cameras are missing. REQ-RND-019 |
| Pictures without a window |  |  | ✅&nbsp;Yes | Used by the picture tests in CI |
| Shaders reloaded while running |  |  | ❌&nbsp;No | Planned during all steps |

## Platforms

| Feature | Techniques | Found in | Vibe | State and plan |
|---|---|---|---|---|
| Windows, Linux, macOS |  | U H G O B | ✅&nbsp;Yes | Vulkan, DX12 and Metal through `wgpu` |
| Web |  | G B | ❌&nbsp;No | Step 12 |
| Phones |  | U G | ❌&nbsp;No | On the engine roadmap as future |
| Virtual reality |  | H G | ❌&nbsp;No | Not planned yet |
| Consoles |  | H | ❌&nbsp;No | Not possible with `wgpu` |

## Keeping it up to date

A pull request that adds, changes or removes a rendering feature changes its row here and in the [status page](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/status/rendering.md), which names the test of each working feature. A study that finds a feature or a technique that is missing here adds it, with its source.

## Sources

Feature lists, read on 2026-12-03:

- Unreal Engine 5.9: [rendering](https://dev.epicgames.com/documentation/en-us/unreal-engine/designing-visuals-rendering-and-graphics-with-unreal-engine), [lighting](https://dev.epicgames.com/documentation/en-us/unreal-engine/lighting-the-environment-in-unreal-engine), [post-processing](https://dev.epicgames.com/documentation/en-us/unreal-engine/post-process-effects-in-unreal-engine), [shading models](https://dev.epicgames.com/documentation/en-us/unreal-engine/shading-models-in-unreal-engine), [anti-aliasing and upscaling](https://dev.epicgames.com/documentation/en-us/unreal-engine/anti-aliasing-and-upscaling-in-unreal-engine), [global illumination](https://dev.epicgames.com/documentation/en-us/unreal-engine/global-illumination-in-unreal-engine), [virtual shadow maps](https://dev.epicgames.com/documentation/en-us/unreal-engine/virtual-shadow-maps-in-unreal-engine). The overview of shadows could not be read
- Unity: [features of the High Definition Render Pipeline](https://docs.unity3d.com/Packages/com.unity.render-pipelines.high-definition@17.0/manual/HDRP-Features.html), [its shadows](https://docs.unity3d.com/Packages/com.unity.render-pipelines.high-definition@17.0/manual/Shadows-in-HDRP.html)
- Godot: [list of features](https://docs.godotengine.org/en/stable/about/list_of_features.html)
- O3DE: [features of the Atom renderer](https://docs.o3de.org/docs/atom-guide/features/) and the list of its components
- Bevy: [list of examples](https://github.com/bevyengine/bevy/blob/main/examples/README.md)

Papers, talks and open implementations are listed, with what was read of each, in the [rendering survey](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/rendering-survey-2026-12-03.md).

Topics for which no paper was read yet, so that the techniques here are only names from the feature lists: hair, cloth, skin and eyes, refraction, physical sky and clouds, volumetric light, water, terrain, vegetation, particles, depth of field, motion blur, texture streaming, and HDR displays.
