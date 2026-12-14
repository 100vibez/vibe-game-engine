# ADR-0006: How surfaces, shadows, indirect light and frames are computed

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-04, with the conditions in "What has to follow" |
| Date | 2026-12-04 |
| Serves | REQ-RND-012 and REQ-RND-017 to REQ-RND-024 |

## Context

The [comparison with a path tracer](https://github.com/100vibez/vibe-game-engine/blob/develop/tools/reference/README.md) showed where the picture was wrong: rough metals lost a quarter of their light, the sun left gaps in its shadows, and the sky lit rooms through their walls. In Sponza with sun and sky, the picture was 15 times too bright. The [benchmark](https://github.com/100vibez/vibe-game-engine/blob/develop/tools/benchmark/README.md) showed that 10,000 objects reached 6 frames per second.

This record holds six choices. The first five were made to repair that, and the last one shows the new range of light. They are in one record because they depend on each other.

**The rule of ADR-0005 was not followed in full.** It asks for a study with at least two candidates before the code. Only ambient occlusion has one. For the six choices here, the code was written first and then compared with the path tracer and with the state before. The section "What was not compared" says what is missing for each. It is accepted as the state from which the studies continue, and not as the result of studies. [ADR-0007](ADR-0007-rendering-standards.md) says what holds from now on.

## Decision

### 1. Light on surfaces keeps its energy

GGX with the height-correlated Smith term, for lamps and for the sky. Light that is reflected more than once between facets is added with the factor of Turquin. What is not reflected enters the diffuse part.

| Scene | Brightness before | Now | Difference before | Now |
|---|---|---|---|---|
| White metal in a white world | 73.7% | 99.9% | 26.3% | 0.3% |
| White plastic in a white world | 105.5% | 100.0% | 5.5% | 0.1% |
| Gold in the sun | 73.7% | 101.7% | 26.3% | 2.7% |
| Plastic in the sun | 100.4% | 100.6% | 2.2% | 0.7% |

### 2. Shadows of the sun are compared with the plane of the surface, and kept

The depth that a surface has at each sample of the shadow map is calculated from its plane. The surface then needs no offset that moves the shadow away from its object. Maps lie around the place of the camera, and are drawn again only when their content can have changed. Still and moving objects have maps of their own.

In Sponza with the sun alone, the difference fell from 14.0% to 5.9%, and FLIP from 0.048 to 0.019.

### 3. Indirect light comes from probes that measure with rays

A grid of probes sends rays through a simplified copy of the scene, in compute shaders. Each probe stores the light that arrives and how far it sees (DDGI). Surfaces take their indirect light from the eight probes around them.

- The rays do not use the hardware for ray tracing, so every platform has the same picture. **The first version of this record gave a wrong reason:** that `wgpu` offers ray queries on Vulkan only. Version 30.0.2 offers them on Metal and DirectX 12 as well, as an experiment, and an Apple M5 reports them. They were never tried here. Their speed and quality are open.
- A probe averages its rounds evenly while nothing changes, and rests after 100. A still scene then costs almost nothing.
- It is off by default (`features.indirect_light`), because scenes have to be lit for it: a closed room without lamps becomes dark.

In Sponza with sun and sky, the brightness went from 1,544% to 107% of the reference. The mean difference is still 16%.

### 4. Solid objects are lit once for each pixel

A first pass stores the surface of each pixel: normals, roughness, reflectance, colour, and glow. A second one computes the light for the whole screen. Transparent objects use the same light functions in a forward pass. This is deferred lighting, and the design had decided against it.

| Sponza, still camera, 1920×1080 on an Apple M5 | Forward | Deferred |
|---|---|---|
| Pass that computes the light | 6.7 ms | 3.1 ms |
| Whole frame | 14.0 ms (72 FPS) | 10.8 ms (93 FPS) |

The pictures are the same in all twelve scenes of the comparison. The surface data was needed in any case, for ambient occlusion and reflections. The reasons of the design against it weigh less than expected: there is one set of light functions for both passes, and the passes share their bindings.

`PipelineTemplate::ForwardPlus` still works. A visibility buffer can replace the first pass later without a change to the second.

### 5. Frames are mixed before tone mapping

Temporal anti-aliasing works on light, before bloom and tone mapping, and knows how the camera and each object moved. The number of frames that a pixel remembers depends on whether it moves and on how well the old colour fits.

On still edges, the difference from 16 samples for each pixel is about a third of what it is without anti-aliasing. In motion, edges are smooth and there is no trail. They are 0.2 pixels off at two pixels of motion in each frame, and softer than in a still picture.

### 6. The exposure comes from a histogram

The brightness of every sixteenth pixel is counted, the darkest and the brightest tenth are left out, and the average of the rest becomes a middle grey. Lagarde and de Rousiers (2014) use a histogram too, because a simple average changes with every small and very bright spot. The limits of a tenth and the speeds were chosen by us and not compared.

Update (2026-12-14, #741): the average becomes 0.104 and not 0.18, so that the exposure is the one of `CameraExposure` (ADR-0040) with the EV100 of a light meter (REQ-RND-023, criterion 7).

## Sources

| Choice | Read | Named in the code and not read for this work |
|---|---|---|
| 1 | Turquin 2019, Fdez-Agüera 2019, and Lagarde and de Rousiers 2014, all in parts | Heitz 2014 |
| 2 | | Isidoro 2006. The idea is used from general knowledge |
| 3 | Majercik et al. 2019 and 2021 (DDGI) in parts | Wald 2007, Möller and Trumbore 1997, Rossignac and Borrel 1993, Cigolle et al. 2014 |
| 4 | Burns and Hunt 2013 (visibility buffer), and the survey | |
| 5 | The [survey](https://github.com/100vibez/vibe-game-engine/blob/develop/devlog/research/rendering-survey-2026-12-03.md) has an abstract and a page on the topic | Karis 2014, Salvi 2016, Jimenez 2016 |
| 6 | Lagarde and de Rousiers 2014, section 5.1 | |

## What was not compared

| Choice | Missing |
|---|---|
| 1 | Rough diffuse surfaces (Burley, EON), and occlusion of reflections |
| 2 | Virtual shadow maps, and edges that soften with the distance |
| 3 | Caches of light on the screen (Wright et al. 2022, GI-1.0), and distance fields as the scene for the rays |
| 4 | A visibility buffer. Measured on one Apple GPU only. Such GPUs work in tiles, and a desktop card can behave differently |
| 5 | Upscalers such as FSR. Flicker in a moving picture has no measurement yet. The comparison tool has a moving camera since #288 (`vibe-reference motion`), which compares each frame with the same view held still; flicker between frames is not measured |
| 6 | The average of logarithms, and exposure by the light before it meets the colours of surfaces |

Each of them has to be compared when its topic is studied, with the numbers of this record as what has to be beaten. All of them lie behind the borders of the [renderer design](../rendering/design.md#parts-that-can-be-replaced).

## What has to follow

| What | Why |
|---|---|
| The study of casting rays, with ray queries of the hardware as a candidate | Choice 3 was made without them, for a wrong reason. Indirect light has the largest difference from the reference (16% in Sponza) |
| Forward and deferred lighting are measured on a desktop graphics card | Choice 4 rests on one Apple GPU. If deferred loses there, the default is open again |
| Ambient occlusion in 1.2 ms (REQ-RND-017) | It takes 1.4 ms. The limit stays |
| 1,024 lamps for 1 ms (REQ-RND-024) | They take 1.1 ms. The limit stays |
| Flicker and trails are measured against a reference | Choice 5 was judged without it |

State on 2026-12-05: the first row has its study, which is open again (issue #201). The second row is measured on an RTX 2080 Super, where deferred is not slower (`devlog/measurements/2026-12-rtx-2080-super/README.md`). The other three rows are open. See `devlog/roadmap/rendering-backlog.md`.

## Consequences

- Old scenes look different. Rough metals are brighter, and scenes with `indirect_light` are darker indoors.
- Public types are gone: `DrawCall`, `PbrIndirectPipeline`, the old single shadow map (`ShadowMap` and its relatives), `CascadeSplits`, `CsmParams`, `TaaPipeline` with its settings, `PostProcessPipeline`, `PointLightUniform`, `SpotLightUniform`, `IblManager`, `IrradianceMap`, `PrefilterMap`, and `CubeMapTexture` with its functions. `Skybox` has a picture in place of a texture handle that nothing could fill. Nothing outside of the crates of the engine used them.
- Objects that move do not take part in the rays: they receive indirect light, and neither block nor reflect it.
- A scene larger than the grid of probes gets a grid that follows the camera, with a probe every 2.5 m.
- Lamps are sorted into blocks of the view on the CPU (clusters), as the design had decided before this record. 1,024 lamps cost 1.1 ms in the benchmark.
