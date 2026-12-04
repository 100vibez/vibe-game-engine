# Rendering Survey, 2026-12-03

> **Correction of 2026-12-04:** this text says that `wgpu` has ray queries on Vulkan only. That came from an outdated comment in `wgpu`. Version 30.0.2 also has them on Metal and DirectX 12, as an experiment, and an Apple M5 reports them.

What do published work and shipped engines say about the parts that define the quality of the renderer, and how do our choices compare? This page is the base for [ADR-0005](../../docs/decisions/ADR-0005-choosing-rendering-techniques.md), which says how a technique is chosen from now on.

## Why this page exists

- The [renderer design](../../docs/rendering/design.md) chose its techniques without a single reference.
- Five parts of the renderer (bloom, the lookup table of the light model, the two halves of the light from the sky, and ambient occlusion) name the LearnOpenGL tutorials as a source. Four of them also name an original publication. Ambient occlusion names only tutorials, one of them of 2013.
- Pull request #107 made that ambient occlusion four times faster, and only afterwards did we ask whether it is the right algorithm. It is not the one that the published work of the last ten years recommends.

## How to read it

Every source is marked with what was read: **full** (the text of the paper or slides, searched and read in the relevant parts), **page** (a web page), or **abstract**. A source that could not be read is listed at the end and is not used for any statement. Times belong to the machine named next to them and cannot be compared with ours.

## The most important finding: we have no ground truth

Frostbite's notes on the move to physically based rendering begin with the way of checking a technique, before any technique (Lagarde and de Rousiers 2014, chapter 2, **full**):

1. Compare models with the real world or with measured data.
2. Compare the engine with a path tracer. They wrote an exporter to Mitsuba, and a tool that swipes between both pictures.
3. Add a reference mode to the engine that computes the same integral by brute force, because exporting is too slow for daily work.

They warn that "if the reference is not good, the approximation will not be too", and advise comparing with the original equation and not with another approximation.

XeGTAO did the same for one effect: a ray tracer with 512 samples per pixel in the sample program tunes its constants automatically (README, **page**).

For comparing pictures there is FLIP (Andersson et al. 2020, **full**), which estimates the difference that a person sees when switching between two pictures, with HDR-FLIP for pictures before tone mapping. The implementation is under a BSD license, with a Python tool and a C++ header (**page**). Its authors name one main limit: it does not know that detail can hide a difference, so it can overstate it.

**We have none of this.** Our picture tests show that an effect does something and does not break. They cannot say whether it is right.

## Topic by topic

### 1. Geometry and shading: how triangles become lit pixels

| Source | Read | What it establishes |
|---|---|---|
| Olsson, Billeter, Assarsson: *Clustered Deferred and Forward Shading*, 2012 | full | Clusters beat screen tiles in the worst case, and are competitive even with few lights. Clustered **forward** was about as fast as tiled deferred in their animation, and allows MSAA and special materials. Light lists for up to a million lights. GTX 480 |
| Geffroy, Gneiting, Wang: *Rendering the Hellscape of Doom Eternal*, SIGGRAPH 2020 | full (slides) | A shipped 60 FPS console game that is "fully forward rendered" with few shader variants. Plain clusters were not enough: distant small lights fall into one large cluster, so each pixel picks the shorter list of its cluster and its tile ("never worse than clustered"). Triangles are culled and merged in compute, which removes about 70% of them and saves up to 5 ms. This needs all textures and buffers to be reachable by index |
| Burns and Hunt: *The Visibility Buffer*, 2013 | full | Storing only triangle and instance numbers saves bandwidth. With one or two samples per pixel there was "little to no net benefit"; it pays with more samples and on chips with little memory bandwidth and large caches. They say of Forward+ that it scales poorly with geometry, because everything is submitted twice. GPUs of 2010 to 2013 |
| Karis, Stubbe, Wihlidal: *A Deep Dive into Nanite*, SIGGRAPH 2021 | full | A visibility buffer draws the triangles once per view, removes overdraw and the waste at the edges of tiny triangles, and lets all solid geometry be one draw. About 2.5 ms for the whole buffer and 2 ms for materials at about 2496×1404. The small triangles are drawn in compute with 64-bit atomics, three times faster than the hardware. Leaves and grass stay a problem |
| *Virtual Geometry in Bevy 0.14 and 0.15*, 2024 | page | The same idea in Rust on `wgpu`. 64-bit atomics came with `wgpu` 22. The author advises to "skip software raster until close to the end" |

**Our choice** is clustered forward with a depth pass, and a visibility buffer later.

- **Supported:** clustered forward carries a modern shipped game, and it is the simplest start.
- **Reopened:** the order. We already submit all triangles for depth and normals and again for shading, and the two passes are the largest part of the frame (3 and 5 ms of about 16 in Sponza). The materials that can be reached by number are planned anyway, and they are what both ways need most. Before the frame graph is designed around one of them, both have to be tried on the same scene.
- **Missing in the design:** lists by tile and cluster together, and culling of triangles in compute.

### 2. Shadows of the sun

| Source | Read | What it establishes |
|---|---|---|
| Epic: *Virtual Shadow Maps*, documentation of UE 5.9 | page | Maps of 16,384² split into pages of 128², which exist only where a visible pixel needs them. For the sun, rings that each cover twice the radius of the one before. Pages are kept until a light or an object in them moves. Still and moving objects are kept in separate copies, so that a moving one does not redraw the still ones. Any rotation of the light throws all pages away. Without Nanite it is "likely not a good fit" |
| The same topic in the Nanite notes, 2021 | full | The cost follows the pixels of the screen and not the complexity of the scene, because only needed pages are drawn, at the detail they need |
| Stephano: *Sparse Virtual Shadow Maps*, 2023 | page | The same in a small engine, with a description of a way without sparse textures: one fixed texture for all pages, a page table and 32-bit atomics. That way loses the early depth test. No times are given |
| Pettineo: *A Sampling of Shadow Techniques*, 2013, updated to 2023 | page | Cascades fitted to the visible depth, and the choice of filter. Larger PCF filters cost 0.4 ms on an AMD 7950, filterable maps (EVSM) up to 11.5 ms and leak light |
| Microsoft: *Cascaded Shadow Maps* | page | Fitting, blending and padding of cascades. Says nothing about keeping maps |

**Our choice** is stable cascades, drawn in full in every frame.

- **Confirmed:** keeping maps is right, and REQ-RND-018 describes the right behaviour, whatever the technique.
- **Reopened:** the technique. Cascades that are kept and virtual pages both have to be considered. What the sources agree on is the separation of still and moving objects, which our requirement calls a later improvement. It belongs into the first version.
- **Open:** a sun that moves all day defeats every form of keeping. No source that was read gives a good answer. This is a place for our own research.

### 3. Shadows of many lights

| Source | Read | What it establishes |
|---|---|---|
| Narkowicz, Costa: *MegaLights*, SIGGRAPH 2025 | full | Work per light does not scale: of 50 lights that reach a pixel, 15 are visible, and one gives 80% of the light. A fixed number of rays per pixel goes to lights that are chosen by chance, and the result is denoised. 941 area lights, all with shadows, in 5.5 ms on a PlayStation 5 at 1080p. The shadows need ray tracing, with screen-space rays as a part of it |
| Zhang, Lin, Wyman, Yuksel: *Many-Light Rendering Using ReSTIR-Sampled Shadow Maps*, 2025 | full | The same idea of choosing lights by importance, with ordinary shadow maps for the few chosen ones and rough ones for the rest. With 10 full shadow maps, 11 to 17 ms per frame in three scenes whose lights would need 210 to 611 maps. RTX 4090, everything drawn anew in each frame |

**Our choice** is clusters and one atlas of shadow maps.

- **Confirmed as a base.** It works on every platform.
- **Reopened as the goal for 1,000 lights.** The design promises 1,000 lights, and these sources say that work per light is the wrong way to get there with shadows. The base must leave room for choosing lights by importance.

### 4. Ambient occlusion

| Source | Read | What it establishes |
|---|---|---|
| Therrien, Levesque, Gilet: *Screen Space Indirect Lighting with Visibility Bitmask*, 2023 | full | Replaces the two horizon angles of GTAO by 32 bits per slice, so that light can pass behind thin objects. Closer to a ray-traced reference than GTAO, for 0.01 to 0.02 ms more. 0.5 to 1.1 ms for the samples and 0.3 ms for denoising at 1920×1080 on an RTX 2080. Can also give directional ambient light and one bounce of indirect light (1.1 to 4.3 ms). In half resolution it is four times faster, with more flicker and blur |
| Strugar, McCalla (Intel): *XeGTAO* | page | Open implementation of GTAO (Jimenez et al. 2016) in three compute passes, under the MIT license, no longer maintained. At full resolution and high quality 0.56 ms at 1920×1080 on an RTX 2060, and 2.4 ms on an integrated Intel GPU. Uses a depth pyramid of its own kind; ours keeps other values and cannot be shared |
| Jimenez, Wu, Pesce, Jarabo: *GTAO*, SIGGRAPH 2016 | full (text of the slides) | Solves the integral of ambient occlusion by a formula for each slice of the hemisphere, checked against Monte Carlo at every step. 0.5 ms on a PlayStation 4 at 1080p, at half resolution with one slice per pixel, which needs strong filtering over space and time. Adds several bounces and occlusion of reflections |

**Our choice** was the hemisphere method of the tutorials, now at half resolution.

- **Not supported.** The published methods compute an integral that can be checked against a reference. Ours counts points that are behind something, and has constants that were set by eye.
- **Candidates:** GTAO as the known baseline, and the bitmask method as the better one. Both are compute only and fit the base level. The bitmask method also leads to directional light and indirect light, which we need later.
- The sources were read further in [Study: Ambient Occlusion](study-ambient-occlusion.md).
- Pull request #107 keeps the picture as it was and saves 3 ms. It is a stopgap until one of the candidates replaces it.

### 5. Indirect light

| Source | Read | What it establishes |
|---|---|---|
| Boissé et al. (AMD): *GI-1.0*, 2022 | full | Two caches of light, one on the screen and one in the world, without any preparation of the scene. 1.9 to 3.1 ms on an RX 6900 XT at 1080p, and the authors show Sponza with direct and indirect light in 4.2 ms. Needs a way to cast rays. They use hardware ray tracing, and say that any method works which returns the hit point. They also tried distance fields |

**Our choice** is sky, probes and screen-space effects.

- **Reopened.** The wish to support the games of the next ten years does not fit a design whose only dynamic light over longer distances is a grid of probes. The question behind it is how we cast rays on every platform: `wgpu` has ray queries on Vulkan only. A software way (a tree or distance fields in compute shaders) is the key for indirect light, reflections and many lights at once. It deserves its own study.

### 6. Reflections

| Source | Read | What it establishes |
|---|---|---|
| AMD: *FidelityFX SSSR 1.5* | page | Rays in screen space through a depth pyramid. Rough surfaces get fewer rays, and a denoiser completes them. No ray tracing is needed. The documentation gives no times |

**Our choice** is a fixed number of steps in half or full resolution, without a denoiser. **Reopened:** the pyramid, the number of rays by roughness, and the denoiser are missing.

### 7. Temporal anti-aliasing and upscaling

| Source | Read | What it establishes |
|---|---|---|
| AMD: *FidelityFX Super Resolution 3.1.4* | page | Runs on linear HDR before tone mapping, and replaces temporal anti-aliasing. Needs the motion of every object, depth, exposure, a jittered camera, and textures sharpened by a MIP bias |
| Yang, Liu, Salvi: *A Survey of Temporal Antialiasing Techniques*, 2020 | abstract | Divides the problem into gathering samples and checking the history |
| Arm: *Accuracy Super Resolution* | page | An upscaler made from FSR 2 for phones, under the MIT license |

**Our design** says the same: HDR, before tone mapping, with the motion of objects. **Confirmed.** Our code does the opposite today (after tone mapping, with the motion of the camera only), and every denoiser in the other topics depends on this step. It has to come earlier than step 8.

### 8. Materials, light units and exposure

| Source | Read | What it establishes |
|---|---|---|
| Guy, Agopian: *Physically Based Rendering in Filament* | page (parts) | Exact height-correlated visibility term, compensation for lost energy from a table that exists anyway ("negligible" cost), occlusion for specular light, photometric units and a camera with aperture, shutter and sensitivity. Lambert for diffuse light, on purpose |
| Lagarde, de Rousiers: *Moving Frostbite to PBR*, 2014 | full (parts) | All lights in photometric units. Light is multiplied by the exposure before it is stored, which limits numerical problems |
| Turquin: *Practical multiple scattering compensation*, 2019 | full | Microfacet models with one bounce lose energy with growing roughness, so that rough metals look dull and dark. Compares ways to repair it |
| Fdez-Agüera: *A Multiple-Scattering Microfacet Model for Real-Time Image-Based Lighting*, 2019 | full | The same for light from the sky, with the table that the split-sum method already has, and with very little overhead |
| Portsmouth, Kutz, Hill: *EON*, 2025 | full (parts) | A rough diffuse model that keeps energy. Source code is included |
| *OpenPBR Surface* 1.1.2, 2026 | page (parts) | A common material model of the film and 3D industry, with a list of white-furnace tests |

**Our shader** has one-bounce GGX with an approximated visibility term, Lambert, no compensation, no units and a fixed exposure.

- **Confirmed:** the design asks for units and automatic exposure.
- **Missing in the design:** compensation for lost energy, occlusion for specular light, light stored with the exposure, and a white-furnace test. These are small and well documented, and most of them change every picture.

## Are the choices of the design still right?

| Choice in the design | Result |
|---|---|
| Data that stays on the GPU, materials by number | Confirmed (Doom Eternal, Nanite) |
| Clustered forward first | Supported, but the order is reopened. Compare it with a visibility buffer on our scene before the frame graph |
| Stable cascades for the sun | Reopened. Compare kept cascades with virtual pages |
| Atlas and clusters for other lights | Confirmed as a base, not as the way to 1,000 lights with shadows |
| Ambient occlusion | Never chosen. GTAO and the bitmask method are the candidates |
| Probes for indirect light | Reopened. First study how to cast rays on every platform |
| Temporal anti-aliasing on HDR, with upscaling | Confirmed, and needed earlier |
| Physical units, automatic exposure | Confirmed |
| Shading model | Incomplete. Energy compensation and specular occlusion are missing |
| `wgpu` as the only API | Not touched by these sources, except that ray queries on Vulkan only is now the limit that matters most |

## Order of the studies

Each study ends with a decision record, as ADR-0005 describes. The order follows what the others need.

1. **Ground truth** (REQ-RND-019). Without it none of the others can be decided.
2. **Shading and light units.** Small, well documented, and the base of every comparison with a path tracer.
3. **Geometry and shading architecture.** Decides the shape of the frame graph.
4. **Temporal anti-aliasing and motion.** All denoisers need it.
5. **Shadows of the sun.**
6. **Ambient occlusion**, together with directional ambient light.
7. **Casting rays on every platform**, then indirect light, reflections and many lights.

## Places for our own research

Places where the sources leave a gap, or where our situation is different. They are ideas for studies, not results:

- A sun that moves all day, with shadow maps that are kept.
- One set of rays and one denoiser for occlusion, reflections and many lights, where the sources have one for each.
- GPUs with shared memory and tiles, such as the Apple M5. Nearly all times above come from desktop cards and consoles.

## Not read

These belong to the topics and could not be read. They are to be read in the study of their topic, before its decision.

- The technical report of GTAO, 2016. The server of the publisher does not answer. The slides of the same work were read afterwards.
- Wright, Narkowicz, Kelly: *Lumen*, SIGGRAPH 2022. The server was too slow to deliver the file.
- Yang et al.: the text of the survey of 2020. Only its abstract was read.
- Epic's report on virtual shadow maps in Fortnite, Blender's notes on its virtual shadow maps, and the ACM article *Adventures in Avoiding DAIS Buffers*. Their sites refuse automatic access.
- Stachowiak: *Stochastic Screen-Space Reflections*, 2015. The page is gone, and the slides were not looked for.
- Nothing was searched yet for: texture compression and streaming, tone mapping, volumetric light, hair and skin, vegetation and water.

## Links

- Andersson et al. 2020: <https://research.nvidia.com/sites/default/files/node/3260/FLIP_Paper.pdf>, code: <https://github.com/NVlabs/flip>
- AMD FSR 3.1: <https://gpuopen.com/manuals/fidelityfx_sdk/techniques/super-resolution-upscaler/>, SSSR: <https://gpuopen.com/manuals/fidelityfx_sdk/techniques/stochastic-screen-space-reflections/>
- Arm ASR: <https://github.com/arm/accuracy-super-resolution>
- Bevy: <https://jms55.github.io/posts/2024-06-09-virtual-geometry-bevy-0-14/>, <https://jms55.github.io/posts/2024-11-14-virtual-geometry-bevy-0-15/>
- Boissé et al. 2022: <https://gpuopen.com/download/GPUOpen2022_GI1_0.pdf>
- Burns and Hunt 2013: <https://jcgt.org/published/0002/02/04/paper.pdf>
- Epic, virtual shadow maps: <https://dev.epicgames.com/documentation/en-us/unreal-engine/virtual-shadow-maps-in-unreal-engine>
- Fdez-Agüera 2019: <https://www.jcgt.org/published/0008/01/03/paper.pdf>
- Filament: <https://google.github.io/filament/Filament.md.html>
- Geffroy et al. 2020: <https://advances.realtimerendering.com/s2020/RenderingDoomEternal.pdf>
- Karis et al. 2021: <https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf>
- Lagarde and de Rousiers 2014: <https://seblagarde.files.wordpress.com/2015/07/course_notes_moving_frostbite_to_pbr_v32.pdf>
- Microsoft, cascades: <https://learn.microsoft.com/en-us/windows/win32/dxtecharts/cascaded-shadow-maps>
- Narkowicz and Costa 2025: <https://www.advances.realtimerendering.com/s2025/content/MegaLights_Stochastic_Direct_Lighting_2025.pdf>
- Olsson et al. 2012: <https://www.cse.chalmers.se/~uffe/clustered_shading_preprint.pdf>
- OpenPBR: <https://academysoftwarefoundation.github.io/OpenPBR/>
- Pettineo 2013: <https://therealmjp.github.io/posts/shadow-maps/>
- Portsmouth et al. 2025: <https://arxiv.org/pdf/2410.18026>
- Stephano 2023: <https://ktstephano.github.io/rendering/stratusgfx/svsm>
- Therrien et al. 2023: <https://arxiv.org/pdf/2301.11376>
- Turquin 2019: <https://blog.selfshadow.com/publications/turquin/ms_comp_final.pdf>
- Jimenez et al. 2016: <https://blog.selfshadow.com/publications/s2016-shading-course/activision/s2016_pbs_activision_occlusion.pdf>
- XeGTAO: <https://github.com/GameTechDev/XeGTAO>
- Yang et al. 2020: <https://research.nvidia.com/labs/rtr/publication/yang2020survey>
- Zhang et al. 2025: <https://research.nvidia.com/labs/rtr/publication/zhang2025many-light>
