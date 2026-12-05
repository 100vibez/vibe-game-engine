# Plan: Comparing the Renderer with Unreal Engine 5

| Field | Value |
|---|---|
| State | Proposed. Nothing is measured until the maintainer accepts it |
| Issue | #162 |
| Rules | [ADR-0007](../decisions/ADR-0007-rendering-standards.md), [REQ-RND-015](../requirements/rendering/REQ-RND-015.md), [the reference scene](design.md#the-reference-scene) |
| Replaces | The proposal of settings in the [study of #162](../../devlog/research/study-unreal-comparison.md#proposal-for-the-comparison), which compared different work |

## Why

The [Renderer Design](design.md#the-reference-scene) asks for two comparisons with other engines. This plan says what each one answers, which features it uses on both sides, and which decision its result serves. A comparison that does not serve a decision is not run.

| | A. The same work | B. The best of each engine |
|---|---|---|
| Question | Is our version of a feature as good and as fast as Unreal's? | How far are we from what is possible in real time today? |
| Settings of Unreal | Only what we have, with the nearest setting of Unreal | The best picture that Unreal reaches at 60 frames per second on the machine |
| Result | For each feature: time on the GPU and distance from the path tracer, beside ours | One picture and one speed, as the target to reach and then to pass |
| Serves | The tuning of features that we have, and the choice of what to work on first | The limits that a study proposes ([ADR-0007](../decisions/ADR-0007-rendering-standards.md), point 1), and the order of the work |

In both, the path tracer is the judge of the picture. Unreal does not show what is right. It shows what is possible.

## Comparison A: the same work

### What has to be equal

1. **Everything that changes the picture** is switched on or off in both engines, as in the table below.
2. **How an engine does the same work** is its own merit, and is left as it is. This includes occlusion culling, asynchronous compute, threads and the order of passes. Each one is written in the report, so that a difference in speed can be explained.
3. When a feature has no equal in Unreal, it is switched off in both engines, and compared only in B.

The second rule is a decision for the maintainer. The other way is to switch these off in Unreal too. That would compare only how fast the shaders are, and would hide what we are missing.

### How close a setting is

| Word | Meaning |
|---|---|
| Same | The same technique. A difference is a difference of quality or speed |
| Near | The same job with another technique. A difference can come from the technique, and the report says so |
| None | Unreal has nothing near. The feature is off in both engines in A |

**Checked** says whether the setting was tried on the engine. Settings that were not tried come from memory and from the documentation. They are tested before the first run ([ADR-0007](../decisions/ADR-0007-rendering-standards.md), point 6).

### Features

These are the features that `vibe-benchmark` switches on (`tools/benchmark/src/main.rs`), and the ones that every picture uses. The words of the left column are those of the [feature matrix](feature-matrix.md).

| Feature | Ours | Unreal | How close | Checked |
|---|---|---|---|---|
| Deferred shading | The default for solid objects | The default (`r.ForwardShading=0`) | Same | Yes |
| Metallic-roughness model | GGX, height-correlated visibility | Default lit model | Same | No |
| Energy compensation | Factor of Turquin | `r.Material.EnergyConservation=True` | Near | Yes |
| Diffuse | Lambert | Default diffuse | To be checked | No |
| Normal, occlusion and emissive maps | From the glTF file | From the same file, by Interchange | Same | Yes |
| Cut-out surfaces | Alpha test | Masked materials | Same | Yes |
| Blended transparency | Sorted by centres | Translucent materials, sorted by object | Near | No |
| Geometry | All triangles of the file | Nanite off, no levels of detail | Same | Partly: Nanite was switched off for four meshes only |
| Compressed textures and mipmaps | BC7, BC5, BC4, made from the source pictures | The formats that Unreal chooses on import | Near | No |
| Anisotropic filtering | 16 | `r.MaxAnisotropy=16` | Same | No |
| Texture streaming | None: all textures are loaded | `r.TextureStreaming=0` | Same | No |
| Sun | One directional light | One directional light, 4 lux for our irradiance of 4 | Same | Yes |
| Cascades for the sun | 1 to 4, filtered with PCF | Virtual shadow maps off (`r.Shadow.Virtual.Enable=0`), the same number of cascades and distance, PCF | Near | No |
| Contact shadows | For the sun | Contact shadow length on the sun | Near | No |
| Light from the sky | Prefiltered cube map and split sum | Sky light with a given cube map | Same | Yes |
| Ambient occlusion | Visibility bitmask, half resolution | Screen-space ambient occlusion, or GTAO if Unreal can still choose it | Near | No |
| Light probes and dynamic global illumination | DDGI | Lumen is the only one. No probes that follow lamps | None | Yes |
| Screen-space reflections | Fixed steps, one ray for four pixels | `r.ReflectionMethod=2`, with Lumen off | Near | No |
| Temporal anti-aliasing | On HDR, before tone mapping | `r.AntiAliasingMethod=2`, at full size (`r.ScreenPercentage=100`) | Same | No |
| Bloom | Fixed settings | Standard bloom | Near | No |
| Automatic exposure | Histogram | Histogram | Near | No |
| Tone mapping | The curve that the benchmark uses | Filmic curve | Near | No |
| Fog, depth of field, motion blur, lens effects, local exposure | We have fog. The others are missing | All off | Off in both | No |

Global illumination is **None**, so it is off in both engines in A. Our DDGI is judged only against the path tracer, and against Lumen in B. A comparison of DDGI with Lumen at a low quality would be a comparison of two techniques, not of two versions of one.

### What is compared

Pictures use the scenes of `vibe-reference`, and speed uses the camera path of `vibe-benchmark`. Pictures are compared in linear light, before exposure, bloom and tone mapping, so those three are off for pictures and on for speed.

| Run | Scene | Features | Measured |
|---|---|---|---|
| A1 | `sponza-sun` | Materials, textures, the sun and its shadows | Picture against the path tracer |
| A2 | `occlusion-sponza`, `occlusion-unseen` | Ambient occlusion alone | Picture against the path tracer |
| A3 | `sponza-full` without indirect light | A1, the sky and ambient occlusion | Picture against the path tracer. The path tracer has the light that bounces, so both engines miss it, by an amount that is written |
| A4 | The path of `vibe-benchmark`, 1920×1080 | All features of the table that are not None | Frames per second, slowest 1%, GPU time per group of passes, memory, time to load |

**Groups of passes.** The passes of the two engines are not the same, so times are added up into groups: depth and surface data, shadows, ambient occlusion, light, reflections, anti-aliasing, and the rest. Which pass goes into which group is written down before the first run.

**Formulas.** Frames per second and slowest 1% as REQ-RND-015 defines them. Pictures with the code of `vibe-reference`: brightness, mean difference and FLIP.

## Comparison B: the best of each engine

The [Renderer Design](design.md#the-reference-scene) defines it as the best picture each engine reaches at 60 frames per second.

1. **Unreal.** The highest scalability level at which the slowest 1% of the path stays at or above 60 frames per second at 1920×1080. Everything is allowed: Lumen with ray tracing on the card, virtual shadow maps, Nanite, and temporal upscaling. The settings and the features that are on are written in the report.
2. **Ours.** The same rule, with what we have.
3. **Measured.** The picture of `sponza-full` against the path tracer, frames per second and slowest 1% on the path.
4. **The list of differences.** Each feature that Unreal uses and we do not is named with its row in the [feature matrix](feature-matrix.md). This list says what we are missing, and is one input for the order of the work.

B does not give a pass or a fail. Its numbers are the target that the limits of a study can point to.

## Before the first run

The [study](../../devlog/research/study-unreal-comparison.md#what-is-not-understood) left four things open. Each has to be understood before numbers are compared:

1. The frame of the path that takes about 0.4 s in every run.
2. A way to measure frame time in the same way in both engines. Our benchmark waits for the GPU after each frame.
3. Whether the picture in game mode has the same light as the picture of the Movie Render Queue.
4. Why a matt floor in the sun is 1.8% too bright.

The version is the stable Unreal 5.9, or 5.8 if 5.9 is not out. The preview is used only to prepare the scripts.

## Open decisions for the maintainer

1. Whether the second rule of A stands: occlusion culling, asynchronous compute and threads stay as each engine has them.
2. Whether global illumination is left out of A, as above.
3. **Where numbers of B may be written.** REQ-RND-015 keeps results of other engines out of this repository. A limit that points to B needs a number. The proposal: the results stay in the separate repository, and a requirement may name a target that is derived from them, with a link.
4. Whether the numbers of Unreal in the study of #162 (the brightness against the path tracer) stay, or are moved out under the same rule.
5. Whether the scripts get a repository on GitHub, and whether it is public.
6. When A4 is run. The [stages of the reference scene](design.md#the-reference-scene) expect our speed to reach that of other engines after step 6. An earlier run gives the starting point.
