# Study: Casting Rays, Indirect Light and Denoising

| Field | Value |
|---|---|
| State | **Not finished.** The maintainer rejected the pictures of the first round on 2026-12-05: the proposed limits passed pictures that are not good enough. Section 9 has the second round. Sections 6 and 8 are not valid until it ends |
| Started | 2026-12-04, issue #178 |
| Rule | [ADR-0005](../../docs/decisions/ADR-0005-choosing-rendering-techniques.md) and [ADR-0007](../../docs/decisions/ADR-0007-rendering-standards.md) |
| Leads to | [ADR-0009](../../docs/decisions/ADR-0009-rays-and-indirect-light.md) (proposed), REQ-RND-027 and REQ-RND-028 (proposed) |

## Questions

1. How does the engine find what a ray hits, on every platform?
2. How is indirect light gathered with these rays?
3. How is the noise removed that few rays leave?

[ADR-0006](../../docs/decisions/ADR-0006-light-and-frame.md) asks for this study first. Indirect light has the largest difference from the path tracer, and its technique was chosen without a comparison.

## Today

A grid of probes measures the light with rays through a simplified copy of the scene, in compute shaders (DDGI). Surfaces read the eight probes around them. In Sponza with sun and sky the brightness is right within 7%, and the mean difference from the path tracer is 16.3%. Small shadows of indirect light are missing, because the probes are almost 2 m apart. Objects that move neither block nor reflect indirect light. The feature is off by default.

## 1. Sources

| Source | Read |
|---|---|
| Wright, Narkowicz, Kelly, SIGGRAPH 2022, course [*Advances in Real-Time Rendering*](https://advances.realtimerendering.com/s2022/index.html): probes on the screen with a cache of surfaces | The slides with their notes, as text. The pictures were not seen |
| Ouyang et al.: [*ReSTIR GI: Path Resampling for Real-Time Path Tracing*](https://research.nvidia.com/publication/2021-06_restir-gi-path-resampling-real-time-path-tracing), 2021 | The paper |
| Schied et al.: [*Spatiotemporal Variance-Guided Filtering*](https://research.nvidia.com/publication/2017-07_spatiotemporal-variance-guided-filtering-real-time-reconstruction-path-traced) (SVGF), 2017 | The paper |
| Schied, Peters, Dachsbacher: [*Gradient Estimation for Real-Time Adaptive Temporal Filtering*](https://cg.ivd.kit.edu/atf.php) (A-SVGF), 2018 | The method and the results, in parts |
| Boissé et al. (AMD): *GI-1.0*, 2022 | Read for the survey of 2026-12-03 |
| Majercik et al.: *DDGI*, 2019 and 2021 | In parts, for ADR-0006 |
| JMS55, two articles of 2025 on a real-time path tracer that uses the ray queries of `wgpu` | The second in full, the first to about two thirds |
| Stachowiak, 2021 to 2022, notes on the indirect light of an experimental open-source renderer | About two thirds |
| NVIDIA: [NRD](https://github.com/NVIDIA-RTX/NRD) (ReBLUR, ReLAX, SIGMA) | Half of the readme, and the whole license |
| AMD: [*FSR Ray Regeneration*](https://gpuopen.com/amd-fsr-rayregeneration/) | The page |
| Apple: *Go further with Metal 4 games*, WWDC 2025, the part on denoising | The transcript of that part |
| Intel: [Open Image Denoise](https://www.openimagedenoise.org/) | The page |
| `wgpu` 30.0.2: [`ray_tracing.md`](https://github.com/gfx-rs/wgpu/blob/v30.0.2/docs/api-specs/ray_tracing.md), its tracking issue [#6762](https://github.com/gfx-rs/wgpu/issues/6762), issue [#9215](https://github.com/gfx-rs/wgpu/issues/9215), and the code about acceleration structures | All of them |
| WebGPU: [issue 535](https://github.com/gpuweb/gpuweb/issues/535) about ray tracing | The discussion |

**Not read:** Zhdan, *ReBLUR* (Ray Tracing Gems II, chapter 49), because the publisher asks for a login. The talk on surfels of EA SEED (2021) and the paper on radiance cascades (Sannikov), because the files were too large for the reader. AMD's pages on Brixelizer GI and on its denoiser gave only a summary without numbers. Nothing of them is used below as a fact.

### What they establish

**Casting rays**

- There are two published ways, and one system offers both and lets a project choose. Rays through distance fields run on every platform, and cannot see skinned meshes or thin walls. Rays through triangles with the hardware are needed for mirror reflections and for light from skinned meshes (Wright 2022).
- Which one is faster depends on the scene. On a PlayStation 5 at 1080p, the rays of the final gather take 0.94 ms against 10.03 ms in a scene where a hundred meshes overlap at each place, and 1.21 ms against 1.41 ms in a tidy one (Wright 2022).
- The path tracer of JMS55 uses the ray queries of `wgpu` only, and waits for more: `wgpu` has no ray tracing pipelines and no reordering of rays yet (JMS55).
- A browser has no ray tracing. The first proposals for WebGPU were opened in November 2026 and none is accepted.

**Gathering indirect light**

- All four systems that were read gather in two levels. Something close to the pixel is exact and noisy, and a cache in the world answers what the rays hit: Wright 2022 (probes on the screen, and a cache of surfaces), GI-1.0 (probes on the screen, and a hash table), Stachowiak (ReSTIR at each pixel, and a grid of voxels), JMS55 (ReSTIR at each pixel, and a hash table).
- Probes in the world alone, which is what we have, look flat: "the irradiance was calculated at the probe, not the pixel, which causes leaking and over-occlusion" (Wright 2022, about the authors' own earlier attempt), and GI-1.0 says the same.
- Wright 2022 rejected rays from every pixel with a denoiser on the screen, as too expensive and weak where surfaces appear. Their system traces from one probe for every 16×16 pixels and filters in the space of the probes. The rays come to 1/16 of a ray for each pixel at 60 frames per second, and to 1/4 at 30.
- ReSTIR GI reuses the paths of earlier frames and of neighbours. With one path for each pixel, the squared error falls by 9.3 to 166 times against plain path tracing. It adds 8 to 18 ms at 1080p on an RTX 3090. Its authors write that this "may still be too high", since games usually leave less than 2 ms for indirect light, and propose smaller buffers for that case. Stachowiak and JMS55 use it at half or full size with fewer neighbours.

**What it costs in published systems, at 1080p**

| Source | Machine | Indirect light | With reflections |
|---|---|---|---|
| Wright 2022, 60 frames per second | PlayStation 5 | 2.0 to 4.1 ms | 2.8 to 6.4 ms |
| Wright 2022, 30 frames per second | PlayStation 5 | 4.0 to 6.7 ms | 4.6 to 11.3 ms |
| Stachowiak | Radeon RX 6800 XT | 2.9 ms | 5.1 ms |
| GI-1.0 | Radeon RX 6900 XT | 1.9 to 3.1 ms | |
| JMS55, 1600×900 | RTX 3080 | 0.6 to 4.4 ms with its cache, and 6.1 ms for its denoiser | |

The budget that the authors of Wright 2022 give themselves is 4 ms at 60 and 8 ms at 30 frames per second, for indirect light, reflections, transparent surfaces and fog together.

**Denoising**

- The published baseline is SVGF: it mixes each pixel with its own past, measures how much it still varies, and blurs five times, more where the variance is high. 4.4 ms at 1280×720 and about 10 ms at 1920×1080 on a Titan X (Pascal). Its authors name its limits: light lags behind when it changes, and reflections blur.
- A-SVGF measures how much the light changed, with a few paths that are repeated with the old random numbers, and forgets the past where it did. Its temporal part takes 2 ms at 1080p.
- NRD is what most shipped games use: 2.55 ms at 2560×1440 on an RTX 4080. **Its license does not fit us:** it forbids use that would put its code under an open source license (clause 4e), and it was not written for other shading languages. This is our reading and not legal advice.
- The denoisers that learn belong to one vendor each. DLSS Ray Reconstruction runs on NVIDIA cards only. FSR Ray Regeneration needs a Radeon RX 9000 and DirectX 12. Apple's denoised upscaler is part of MetalFX. None can be reached through `wgpu`. Solari uses DLSS only and is, in its author's words, "NVIDIA only in practice".
- Open Image Denoise is open, but it is made for single pictures and names no time for a frame.
- Every source says the same about the weak points: places that just came into view, light that changes, and small bright lights.

## 2. What the platform offers

ADR-0007 asks that such facts come from a device. Asked from an Apple M5 with `wgpu` 30.0.2 on Metal:

| Question | Answer |
|---|---|
| Are ray queries there? | Yes, as `EXPERIMENTAL_RAY_QUERY`. Asking for it needs `unsafe`, and `wgpu` promises no stable interface for it |
| Do they find the right triangle? | 0 of 1,500 pixels differ from a search over all 3.7 million triangles on the CPU |
| How long does the structure of Sponza take to build? | 110 to 170 ms for 3.7 million triangles in 115 meshes. The list of objects takes 0.5 ms |
| Can a structure be updated when a mesh bends? | No. The code says "only rebuild is implemented". A skinned mesh is built anew in each frame |
| Can a shader reject a hit, as leaves with holes need? | Yes. Candidates arrive with the right distance and place, and what the shader rejects is not hit |
| Is the known fault of Metal real ([#9215](https://github.com/gfx-rs/wgpu/issues/9215))? | Yes. When the meshes and the list of objects are built in two submissions without waiting, rays hit nothing: 0 of 20 runs were right. In one call, or with a wait, 20 of 20 |
| Ray tracing pipelines? | Not there. `wgpu` calls them "in development" |

**RTX 2080 Super, Vulkan, 2026-12-10** (issue #184, [measurements of 2026-12-10](../measurements/2026-12-rtx-2080-super-rays/README.md)), with `wgpu` 30.0.2 and the driver 615.78.08: ray queries are reported and work. 0 of 1,500 pixels differ from the CPU. The structure of Sponza is built in 49 to 54 ms. The fault of Metal is not there: two submissions without a wait are right in 20 of 20 runs. The shader rejects hits as on the M5. The OpenGL adapter of the card does not offer ray queries. DirectX 12 was not asked: the machine runs Linux.

## 3. Candidates

**How rays are cast**

| | Candidate | Runs on |
|---|---|---|
| H | Ray queries of the device, on all triangles | Vulkan, DirectX 12 and Metal with a GPU that has them. Experimental in `wgpu` |
| S | The tree of boxes of the engine, walked in a compute shader, on all triangles | Everywhere, also at the base level |
| S′ | The same on the simplified copy of the scene, as today | Everywhere |

Not compared: distance fields (Wright 2022). They need a tool that turns each mesh into one, they cannot see thin walls and skinned meshes, and they pay off where many meshes overlap. They stay a candidate for such scenes.

**How indirect light is gathered**

| | Candidate |
|---|---|
| 0 | Probes in a grid, as today, measured until they do not change |
| 1 | One path from each pixel |
| 2 | One path from each pixel, reused over time and from neighbours (ReSTIR GI) |
| 1h, 2h | The same from a quarter of the pixels (half size), enlarged along the edges of the surfaces |

Not compared: probes on the screen, as Wright 2022 and GI-1.0 place them. They are the answer of the two fastest systems above, and a program for them is as large as the three others together. Section 7 says when they have to be compared.

**How the noise is removed**

| | Candidate |
|---|---|
| A | Nothing |
| B | The average over time alone, of up to 32 frames |
| C | SVGF as published, which mixes a fifth of each new frame in |
| C′ | SVGF with a twentieth, which is calmer and slower |

Not compared: A-SVGF and ReBLUR, which are improvements of C and are measured against it when they are built. The denoisers of NVIDIA, AMD and Apple, because `wgpu` cannot reach them.

## 4. Comparison

### How it was measured

Four programs were written for this study. They are on the branch `study/178-ray-programs` and not in the engine. The largest draws a scene with ray queries alone and runs the candidates on it, at 1920×1080 on an Apple M5.

- **Scenes.** Intel Sponza from the first camera of its file. The same from its third camera, with which nothing was chosen. And a closed room with one door, through which all light enters, which is the case that every source calls hard. Nothing was chosen with the room either.
- **Light.** A sun, an evenly bright sky, and up to four bounces. Each surface has one colour, the average of its texture. Reflections are left out.
- **What is right.** The same light from 16,384 paths for each pixel. The tables say how much noise is left in it. A candidate cannot be shown to be closer than that.
- **Measures.** The mean difference as a part of the light, as in the [comparison tool](../../tools/reference/README.md), for the indirect light alone and for the whole picture. FLIP of the whole picture. Flicker: how much a pixel of a still picture changes from frame to frame, as a part of the light.
- **Checked first:** the average of 200 frames of candidate 1 has 100.0% of the light of the reference in both scenes.

All settings are those of the papers. Nothing was tuned, so no scene was used for tuning.

### Rays

1920×1080, one ray for each pixel, Sponza with 3.7 million triangles. Each pass was timed alone.

| | H: ray queries | S: software, all triangles | S′: software, simplified to 1.1 million |
|---|---|---|---|
| First hit from the camera | 2.7 ms | 6.9 ms | 6.2 ms |
| Shadow ray to the sun | 2.1 ms | 3.8 ms | 3.6 ms |
| One bounce in a random direction | 3.9 ms | 21.4 ms | 19.4 ms |
| The bounce and a shadow ray at its end | 7.5 ms | 33.5 ms | 30.0 ms |
| Building the structure | 0.11 s on the GPU | 1.7 s on the CPU | 0.5 s on the CPU |
| Memory | not known on the M5. On an RTX 2080 Super (2026-12-10): at most about 530 MiB for the structures with their scratch memory and the driver's share; the whole program takes 751 MiB | 363 MB | 108 MB |

Rays in random directions are what indirect light needs, and there the hardware is 4.5 to 5.5 times as fast. A simpler copy of the scene helps the software way by a tenth only.

### Time of a frame

Times of single passes cannot be added on this GPU: passes that do not depend on each other run at the same time. So whole frames were sent without a pause, and the table says how much longer a frame takes with each candidate than without indirect light. Paths have one bounce here, because an engine takes the further ones from a cache.

| | Sponza, all pixels | Sponza, a quarter of the pixels | Room, a quarter of the pixels |
|---|---|---|---|
| 1 + A: paths alone | 6.6 to 8.2 ms | 2.0 to 2.6 ms | 1.5 ms |
| 1 + B: average over time | 9.5 to 11.8 ms | 2.9 to 3.7 ms | 2.2 ms |
| 1 + C: SVGF | 28.0 to 34.7 ms | 8.6 to 9.9 ms | 7.6 ms |
| 2 + A: ReSTIR GI alone | 14.2 to 15.4 ms | 4.7 to 5.1 ms | 2.8 ms |
| 2 + C: ReSTIR GI and SVGF | 36.3 to 42.8 ms | 10.7 to 12.1 ms | 9.4 ms |

The two values for Sponza are its two cameras. The program is not optimised: it keeps everything as 32-bit numbers in buffers, where an engine uses smaller textures. Even so, the weight is clear. **The paths are cheap, and the published denoiser costs three times as much as they do.** The room has 192 triangles and costs almost the same as Sponza, so the time goes into reading and writing pixels and not into the rays.

### Quality with a still camera

The mean difference of the indirect light from the reference, after 64 frames. In brackets: the same for the whole picture, and FLIP of the whole picture. The reference still has a noise of 1.8% (Sponza), 2.1% (third camera) and 3.0% (room).

| | Sponza | Sponza, third camera | Room |
|---|---|---|---|
| 0: probes | 17.5% (8.3%, 0.197) | 19.4% (5.1%, 0.204) | 7.9% (7.9%, 0.142) |
| 1 + A: paths alone | 154% | 161% | 183% |
| 1 + B: average over time | 18.4% (8.7%, 0.163) | 19.3% (5.1%, 0.158) | 23.1% (23.1%, 0.239) |
| 1 + C: SVGF | 12.0% (5.7%, 0.156) | 12.0% (3.1%, 0.149) | 13.9% (13.9%, 0.227) |
| 1 + C′: SVGF, slower | 8.1% (3.8%, 0.107) | 7.4% (2.0%, 0.097) | 5.5% (5.5%, 0.101) |
| 2 + A: ReSTIR GI alone | 24.0% (11.4%, 0.149) | 26.7% (7.0%, 0.145) | 40.1% (40.1%, 0.322) |
| 2 + C: ReSTIR GI and SVGF | 5.8% (2.7%, 0.075) | 5.2% (1.4%, 0.064) | 4.3% (4.3%, 0.079) |
| 2h + C: the same from a quarter of the pixels | 7.9% (3.7%, 0.094) | 5.9% (1.6%, 0.076) | 4.4% (4.4%, 0.080) |

Indirect light is 51% of the light in the first picture of Sponza, 26% in the second, and all of it in the room.

Brightness and flicker, in the same order of scenes:

| | Brightness against the reference | Flicker |
|---|---|---|
| 0: probes | 108%, 105%, 101% | none: they were left to settle |
| 1 + C: SVGF | 93%, 91%, 86% | 2.1%, 1.0%, 1.8% |
| 1 + C′: SVGF, slower | 97%, 96%, 96% | 0.6%, 0.3%, 0.6% |
| 2 + C: ReSTIR GI and SVGF | 99%, 98%, 99% | 0.4%, 0.2%, 0.5% |
| 2h + C | 99%, 99%, 99% | 0.5%, 0.3%, 0.6% |

What the pictures show, and the numbers do not: ReSTIR GI with SVGF has soft patches of a few percent on large even walls, which move slowly. The probes of the study program show their cells on the walls of the room, so the room looks worse with them than 7.9% says. The probes of the engine are filtered better than those of the program, and are judged by the engine's own comparison (16.3%), not by this line.

### Quality while the camera moves

The camera moves sideways at 2 m/s and turns at 15° per second, at 60 frames per second. The mean difference of the indirect light after one second:

| | Sponza | Sponza, third camera | Room |
|---|---|---|---|
| 1 + C: SVGF | 12.6% | 12.4% | 14.6% |
| 1 + C′: SVGF, slower | 9.8% | 8.7% | 7.6% |
| 2 + C: ReSTIR GI and SVGF | 9.7% | 9.0% | 7.2% |
| 2h + C | 12.3% | 10.4% | 8.2% |

Motion costs the best candidate 3 to 4 points. A quarter of the pixels loses 1 to 3 points more, at the places that come into view.

### When the light changes

The sun jumps to another direction. In Sponza, the old indirect light differs from the new one by 38.6%. The mean difference from the new reference, some frames after the jump:

| Sponza | +1 | +4 | +8 | +16 | +32 | +64 |
|---|---|---|---|---|---|---|
| 1 + C: SVGF | 36.2% | 23.5% | 16.2% | 13.5% | 13.7% | 14.0% |
| 1 + C′: SVGF, slower | 39.9% | 35.0% | 29.7% | 22.0% | 14.0% | 9.8% |
| 2 + C: ReSTIR GI and SVGF | 40.7% | 39.0% | 35.8% | 29.2% | 19.4% | 10.6% |
| 2h + C | 42.2% | 40.6% | 37.5% | 30.9% | 21.3% | 12.7% |

The third camera gives the same within 2 points. In the room, the jump changes the light by 9% only, and says little.

**This is the weak point.** ReSTIR GI keeps its paths for up to 30 frames, and the light at their ends is the old one. After a quarter of a second, three quarters of the error are still there, and after a second it has not settled. Plain SVGF is there after 8 to 16 frames. Both papers name the cure. ReSTIR GI traces the kept paths again every sixth frame and drops those whose light has changed ("sample validation"). A-SVGF measures the change with a few repeated paths and forgets the past where it is large. Neither is in the study program.

## 5. What the comparison shows

1. **Rays: the hardware, where it is there.** It is 4.5 to 5.5 times as fast for the rays that indirect light needs, it builds 3.7 million triangles in a tenth of a second where the CPU takes 1.7 s, and it can move objects for half a millisecond in a frame. It is experimental in `wgpu` and absent on the web, so the software way has to stay, with the same answers.
2. **Gathering: at the pixel, with reuse.** ReSTIR GI with a denoiser has less than half of the difference of the probes in Sponza with a still camera, and a half to two thirds of it while the camera moves. It shows the small shadows that the probes cannot. Without reuse, the same denoiser loses 7% to 14% of the light and flickers about four times as much.
3. **A quarter of the pixels is enough.** It costs 0 to 2 points with a still camera and a third of the time.
4. **Neither part works alone.** Paths without a denoiser are noise (154%). ReSTIR GI without one is worse than the probes.
5. **The published denoiser is the largest cost and has to be replaced or made much cheaper.** It takes 6 to 7 ms of the 11 to 12 ms at a quarter of the pixels.
6. **The lag after a change of light is not solved** by any candidate as measured.
7. **Probes keep two uses.** They are the method for the base level, where rays cost 20 to 30 ms. And they can answer what a path hits, which the four engines of section 1 all do with a cache in the world. This was not measured here: the program follows each path to its end.

## 6. Proposal

The decision is proposed in [ADR-0009](../../docs/decisions/ADR-0009-rays-and-indirect-light.md). In short:

- **Rays behind one interface, with two back ends.** Ray queries are the default where the device reports them and a check at the start passes. The tree of boxes in compute shaders is the default everywhere else. A setting can force either.
- **Indirect light as a setting with three values:** off, probes (as today), rays. With rays, a quarter of the pixels cast one path each, ReSTIR GI reuses them, and the probes give the light of further bounces.
- **Our own denoiser, in WGSL, behind an interface.** It starts from SVGF, since it is the published baseline and is measured. Each improvement (validation of kept paths, gradients as in A-SVGF, what ReBLUR does once it is read) has to beat the one before it in the tables of this study. A denoiser of a vendor can be added behind the same interface when `wgpu` reaches one.

### Proposed limits

ADR-0007 asks for limits before the code. They become [REQ-RND-027](../../docs/requirements/rendering/REQ-RND-027.md) and [REQ-RND-028](../../docs/requirements/rendering/REQ-RND-028.md) when the maintainer accepts them. The views and measures are those of this study, and the third camera and the room stay out of tuning.

| Limit | Value | Where it comes from | The study program |
|---|---|---|---|
| Time of indirect light at 1920×1080 on an Apple M5 | at most 4 ms | The budget of Wright 2022 for 60 frames per second. Wright 2022, Stachowiak and GI-1.0 take 1.9 to 4.1 ms on their machines. Sponza takes 10.7 to 12.2 ms today, so 4 ms keep it at 60 | **10.7 to 12.1 ms.** Missed |
| The same on an RTX 2080 Super | at most 4 ms, to be confirmed | Measured on 2026-12-10 with Vulkan (issue #184, [measurements of 2026-12-10](../measurements/2026-12-rtx-2080-super-rays/README.md)). Each candidate in Sponza costs 1.6 to 2.5 times less time there than in the table of the time of a frame in section 4 | **4.8 to 4.9 ms** in Sponza, 3.7 ms in the room. Missed |
| Indirect light with a still camera, after 64 frames | at most 8%, in each of the three views | The published techniques reach it without tuning. It is less than half of the probes in Sponza | 7.9%, 5.9%, 4.4% |
| FLIP of the whole picture, still | at most 0.10 | as above | 0.094, 0.076, 0.080 |
| Brightness | within 3% | The paths have no bias (100.0%), so the rest is the denoiser's | 99%, 99%, 99% |
| Flicker with a still camera | at most 0.5% | What full size reaches. No source gives a number in this measure | 0.5%, 0.3%, 0.6%. Missed in the room |
| Indirect light after a second of motion | at most 10% | What full size reaches | 12.3%, 10.4%, 8.2%. Missed |
| After the sun jumps | at most 15% after 16 frames, and 10% after 32 | Plain SVGF follows in 8 to 16 frames, and both papers have a cure for the lag | 30.9% and 21.3%. Missed |
| The engine's comparison with Cycles, `sponza-full` | at most 12%, today 16.3% | In the study program the whole picture gains 4.5 points | not applicable |

Four of the nine are missed by the program as it is. That is the work, and not a reason to move them.

## 7. What is not known

- **Probes on the screen were not compared.** Wright 2022 and GI-1.0 use them, and they are the two fastest systems of section 1. They have to be compared before more work goes into the denoiser, if the limit of 4 ms or the limit for motion is still missed when the first version in the engine has been made as cheap as the sources say it can be (smaller textures, fewer passes).
- **One machine.** Everything is from an Apple M5, except the facts of section 2, the memory of the structures and the time of a frame, which were also measured on an RTX 2080 Super with Vulkan on 2026-12-10 (issue #184, [measurements of 2026-12-10](../measurements/2026-12-rtx-2080-super-rays/README.md)). The quality was not measured there. DirectX 12 is still open, and the size of the structures alone is not known.
- **A simple light.** Each surface has one colour, there are no reflections, no small bright lamps and no glowing surfaces. Small lights are what every source calls hard.
- **No skinned meshes.** `wgpu` cannot update a structure, so they are rebuilt in each frame. What that costs was not measured.
- **The reference is ours.** It is a path tracer written for this study, checked against itself only. The engine's comparison with Cycles is the independent one.
- **ReBLUR was not read,** and it is what most shipped games use.
- **`wgpu` can change the interface** of ray queries in any version.

## 8. Steps

Each step is an issue of its own and ends with the measurements of this study.

1. The interface for rays, with both back ends and the check at the start (REQ-RND-027). The probes use it, and get the hardware where it is there.
2. Paths from a quarter of the pixels with ReSTIR GI, and SVGF in small textures, as the setting `Rays`. Measured against all limits.
3. Validation of the kept paths, for the lag.
4. The cheaper denoiser, or the comparison with probes on the screen, as section 7 says.
5. Reflections reuse steps 1 and 4, and get their own study.

## 9. Second round, 2026-12-05

The maintainer looked at the pictures of the candidates and found the indirect shadows coarse and patchy in all of them, also in ReSTIR GI with SVGF from all pixels. **The bar is what shipped commercial engines show,** not what an untuned program reaches. The limits of section 6 passed these pictures, so they measured the wrong thing: a mean difference does not see patches that are weak but wide, or shadow edges that are soft.

### New measures

- **Patches:** the mean difference after averaging blocks of 16×16 pixels, which removes the fine noise and leaves what the eye sees as stains.
- **Shadow edges:** the mean difference at the tenth of the pixels where the indirect light of the reference changes fastest.
- **Flicker of patches:** how much the blocks change from frame to frame.

### What was added

Two candidates that the first round left out, written in a day from the talks and not tuned:

- **Probes on the screen** (Wright 2021 and 2022): one probe for each 16×16 or 8×8 pixels, 64 rays for each, which prefer the directions that were bright in the frame before. The light of a probe as spherical harmonics, shared with the eight neighbours in the same plane. Each pixel reads four probes around a place that jumps from frame to frame, and a filter over time of 16 frames follows. Optional short rays from each pixel for the detail below the distance of the probes. **Left out:** the cache in the world for far light, the cache of surfaces that answers a ray, more probes where the geometry is fine, and the rejection of light that a neighbour saw from another side.
- **A recurrent blur** (Zhdan 2020, from the slides of the talk, which is now read): a blur before the accumulation, up to 32 frames with equal weights, two blurs whose radius shrinks as the history grows and with the distance of what the rays hit, and a last step that holds the picture still. **Left out:** the rebuilding of lost history from smaller pictures, and the guard against lag.

Further bounces from the grid of probes in place of longer paths were tried too. In the room this did not lower the noise: the noise comes from the first bounce, which has to find the door.

### Results with a still camera, after 64 frames

Difference of the indirect light, patches, shadow edges, flicker of patches. The reference has 4,096 (room) and 8,192 (Sponza) paths for each pixel here, so the first number has a floor of about 3% to 6%.

| | Sponza | Sponza, third camera | Room |
|---|---|---|---|
| Probes in a grid | 17.6%, 13.2%, 33.7%, none | 19.6%, 17.7%, 38.1%, none | 9.6%, 4.4%, 13.2%, none |
| ReSTIR GI and SVGF | 6.2%, 2.4%, 15.3%, 0.32% | 5.7%, 2.7%, 12.5%, 0.44% | 6.8%, 1.7%, 7.7%, 0.35% |
| The same from a quarter of the pixels | 8.3%, 3.4%, 22.1%, 0.53% | 6.4%, 3.2%, 16.0%, 0.63% | 6.9%, 1.8%, 9.0%, 0.50% |
| ReSTIR GI and the recurrent blur | 12.3%, 5.0%, 25.0%, 0.27% | 11.9%, 6.5%, 23.9%, 0.40% | 12.1%, 6.3%, 15.3%, 0.42% |
| Probes on the screen, 16 pixels | 10.8%, 6.4%, 25.3%, 0.99% | 8.4%, 5.7%, 19.0%, 1.19% | 9.2%, 4.1%, 18.5%, 1.64% |
| The same with short rays | 12.5%, 8.6%, 26.3%, 0.97% | 10.1%, 8.2%, 21.8%, 1.21% | 9.6%, 4.4%, 18.7%, 1.62% |
| Probes on the screen, 8 pixels, short rays | 10.7%, 7.2%, 22.8%, 0.76% | 8.7%, 6.7%, 18.7%, 0.95% | 8.7%, 3.7%, 13.3%, 1.43% |

### What this shows

1. **The measures now see what the eye saw.** At the edges of indirect shadows, the best candidate is 8% to 15% away where the whole picture says 6%. A quarter of the pixels costs most exactly there (22% in place of 15% in Sponza).
2. **Neither new candidate is better as written.** The probes on the screen have two to three times the patches and their patches flicker three times as much. The recurrent blur loses 3% to 5% of the light and brightens corners. Both are known to work in shipped games, so this measures our one-day versions and the parts that were left out, and not the techniques.
3. **What a shipped renderer reaches is still not known in these measures.** The answer is to measure one in the same views, with the same four numbers. Such measurements are not kept in this repository.
4. **The pictures have to be judged as a player sees them:** with direct light, textures and the anti-aliasing of the engine. The study program has neither textures nor anti-aliasing, and the first page compared pictures of indirect light alone, at twice the brightness, with a full picture by mistake.

### What is proposed now

- The limits of section 6 are withdrawn. New limits use the four measures, and their values come from what a shipped renderer reaches in the same views, not from our program.
- The decision between gathering at the pixel and probes on the screen stays open until both can be seen inside the engine, with its materials.
