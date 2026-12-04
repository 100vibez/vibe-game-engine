# Study: Ambient Occlusion

> **Correction of 2026-12-04:** this text says that `wgpu` has ray queries on Vulkan only. That came from an outdated comment in `wgpu`. Version 30.0.2 also has them on Metal and DirectX 12, as an experiment, and an Apple M5 reports them.

| Field | Value |
|---|---|
| State | Done for the closeness to the reference. Motion is not measured yet |
| Started | 2026-12-03, issue #115 |
| Rule | [ADR-0005](../../docs/decisions/ADR-0005-choosing-rendering-techniques.md) |

## Question

Which method darkens corners, crevices and contacts, so that the result is close to a path-traced reference, stable in motion, and affordable on every platform of the engine?

## Today

The hemisphere method of the tutorials, at half resolution since #107. 16 points above the surface are tested against the depth buffer. A point counts when something is in front of it. The sum is not the integral that defines ambient occlusion. Radius, bias and intensity were set by eye.

## 1. Sources

| Source | Read |
|---|---|
| Jimenez, Wu, Pesce, Jarabo: *Practical Realtime Strategies for Accurate Indirect Occlusion* (GTAO), SIGGRAPH 2016, [slides with notes](https://blog.selfshadow.com/publications/s2016-shading-course/activision/s2016_pbs_activision_occlusion.pdf) | All of the text. The formulas in the pictures were not checked |
| The same authors: technical report of GTAO | **Not read.** The server of the publisher does not answer, at neither of two addresses. The slides point to it for the optimisations |
| Strugar, McCalla (Intel): [XeGTAO](https://github.com/GameTechDev/XeGTAO), MIT license | The whole readme, and the code of the main pass, the depth filter and the denoiser |
| Therrien, Levesque, Gilet: [*Screen Space Indirect Lighting with Visibility Bitmask*](https://arxiv.org/pdf/2301.11376), 2023 | Method, results and conclusion |

### What they establish

**GTAO** solves the integral of ambient occlusion and does not only count.

- The hemisphere is cut into slices. In each slice, the two highest points of the surroundings (the horizons) are searched in the depth buffer, and the part between them is integrated by a formula, with the cosine weight that belongs to it.
- "The core of our methodology" was to compare every step with a Monte Carlo reference.
- Light that bounces more than once is approximated by a small function of the occlusion and the colour of the surface, which was fitted to references. It repairs what is too dark.
- The same data gives occlusion for reflections (GTSO) from the direction with the least occlusion, the bent normal. The authors call it as important as ambient occlusion.
- The budget was 0.5 ms on a PlayStation 4 at 1080p: 0.35 ms for the occlusion and 0.15 ms for denoising. That allows half the resolution and **one** slice per pixel. The result is usable only through a 4×4 filter (16 directions) and a strong filter over time (96 directions).

**XeGTAO** makes it practical on other machines.

- Three compute passes: a depth pyramid, the main pass, a denoiser of 5×5 pixels that respects edges. The filter over time is left to temporal anti-aliasing.
- Full resolution, and at the high level three slices with six samples each. 0.56 ms at 1920×1080 on an RTX 2060, 2.39 ms on an integrated Intel GPU, 1.4 ms at 3840×2160 on an RTX 3070.
- Its constants were found by an automatic search against a ray tracer with 512 samples. They are therefore not free choices, and they are tied to each other: the radius is multiplied by 1.457, and the result is raised to the power of 2.2, which "has no basis in physical light transfer". A further correction in the code carries the comment "I can't figure out the slight overdarkening on high slopes, so I'm adding this fudge".
- The project is discontinued and its repository is archived. There is no version for Vulkan, Metal or WGSL.

**The visibility bitmask** repairs the main weakness of both.

- The depth buffer does not know how thick things are, so a thin pole darkens everything behind it. XeGTAO calls this the "thin occluder conundrum", and shows a setting for it that helps in one scene and harms in another. It is off by default, because the gain was small for its cost.
- The method stores 32 bits for each slice in place of two horizons. Each sample covers the bits between its front and its back, with an assumed thickness. Light can pass behind.
- Closer to the ray-traced reference than GTAO in the pictures of the paper, for about 15 instructions per sample and 0.01 to 0.02 ms more, at 1920×1080 on an RTX 2080.
- It also gives ambient light from several directions, and one bounce of coloured light.
- Its own limits: the thickness is one constant for the whole scene, which leaks light behind thick objects. Finding a better one "remains a difficult problem we leave for future work".

### Statements of the summary that the maintainer brought

| Statement | Checked |
|---|---|
| GTAO is the right baseline | Yes. It is the method that the others measure themselves against |
| XeGTAO is a production-ready starting point under the MIT license | The license is right. It is discontinued, written for DirectX 12, and has to be ported (see below) |
| 0.5 to 2 ms on modern hardware | Agrees with the three measurements above |
| It closely matches ray-traced occlusion | With conditions. The reference assumes a white sky and a scene that the depth buffer can describe. Thin objects are the known exception |
| Stable with temporal anti-aliasing and few samples | Yes, and the reverse is true as well: it depends on it |
| Approximations for several bounces, bent normals for reflections | Yes |
| Other methods for large distances, ray tracing, phones and VR | Not checked. The sources of the summary are secondary. They belong to the study of casting rays |

The summary does not mention the visibility bitmask.

## 2. Candidates

| | Candidate | Why |
|---|---|---|
| 0 | The present method | What has to be beaten |
| A | **GTAO**, in the form of XeGTAO | The best-documented baseline, with open code |
| B | **Visibility bitmask** on the same passes as A | Removes the main weakness of A. The paper says it can be built into any horizon method. Only the core of the main pass differs, so the comparison is fair and cheap |

Not a candidate now: ray-traced occlusion. `wgpu` has ray queries on Vulkan only. It becomes one with the study of casting rays.

### What a port to our platform has to change

Checked in the code of XeGTAO and in `wgpu-types` 30.0.2:

- The depth pass writes five textures at once. The base level allows four storage textures per stage.
- It stores depth with 16 bits. At the base level, 16-bit float textures cannot be written from compute, and 32-bit ones can. The readme says that 16 bits are faster with small errors, so the port has another balance of speed and quality than the original.
- Our depth pyramid cannot be used as it is. It keeps the **nearest** depth of four pixels, for reflections. XeGTAO averages the depths, and prefers the most distant ones.
- The optional 16-bit arithmetic (5 to 20% faster) is not part of the base level.
- The noise is made for temporal anti-aliasing. Ours runs after tone mapping and knows only the motion of the camera, so the temporal part cannot be judged before that is repaired.

## 3. Criteria

Set before any code, as the rule demands. All scenes of REQ-RND-019, with ambient occlusion alone, and the same radius in the engine and in the reference.

| Criterion | Measure | Demand |
|---|---|---|
| Closeness to the reference | Plain error and FLIP, for each scene | Better than candidate 0 in every scene. Between A and B, the lower average decides, unless one fails another criterion |
| Thin objects | The same, in the scene with thin objects in front of a wall | Reported on its own, because averages hide it |
| Baseline is right | A shows what its sources describe: close to the reference on thick objects, too dark behind thin ones | Must be met, or the port has a mistake |
| Time | The whole effect with denoising, at 1920×1080 on an Apple M5. A second machine with a desktop card as soon as there is one | At most 1.2 ms, the limit of REQ-RND-017 |
| Motion without a filter over time | Camera path with a reference for each frame: how much the error changes between frames | Not worse than candidate 0 |
| Motion with temporal anti-aliasing | The same | Measured again when anti-aliasing is repaired |
| Platforms | Runs at the base level | Must be met |
| Large radius | Error at two and four times the default radius | Reported |
| What comes after | Bent normals, occlusion of reflections, directional ambient light | Reported, with the time each adds |

Constants are searched automatically against the reference, as Intel did, and separately for A and B. Scenes that are used for the search are not used for the result.

## 4. Comparison

Made on 2026-12-04 with `tools/reference`, on an Apple M5. All results are at half the resolution, with the same smoothing. Each cell is the mean difference to the reference and FLIP. Smaller is better.

| Method | Samples | Corner | Thin things | Objects | Sponza |
|---|---|---|---|---|---|
| 0: the method before | 16 | 9.0%, 0.132 | 3.6%, 0.074 | 3.8%, 0.075 | 8.6%, 0.168 |
| A: GTAO, horizons without a limit for the thickness | 12 | 3.6%, 0.071 | 3.0%, 0.069 | 1.7%, 0.045 | 6.1%, 0.127 |
| B: bitmask, 5 cm thick | 12 | 8.9%, 0.131 | 4.4%, 0.084 | 4.7%, 0.084 | 8.0%, 0.160 |
| B: bitmask, 10 cm thick | 12 | 6.9%, 0.112 | 3.3%, 0.068 | 3.7%, 0.073 | 7.0%, 0.144 |
| **C: bitmask with connected samples** | 12 | **2.5%, 0.053** | **2.0%, 0.050** | 2.1%, 0.051 | **5.6%, 0.118** |

A and B are not ports of the code of Intel or of the paper. They are the same shader as C with the rules of each method, so that only the method differs. Intel's fitted constants, its depth pyramid and its denoiser were **not** compared.

The settings of C were chosen with these four scenes. At a fifth place, which was not used for that (`occlusion-unseen`), the mean difference fell from 9.6% to 6.0%, and FLIP from 0.175 to 0.125.

### What was found

- **The integral is right.** With 2,048 samples, the corner agrees with its formula within 0.005.
- **The baseline shows what its sources describe.** Horizons are close on thick things and too dark behind thin ones. The effect is much larger with many samples: 10.8% of difference in the scene with thin things, at 512 samples.
- **The bitmask needs many samples.** With few, there are gaps between them, because each hides only its own thickness. The paper uses 8 to 16 samples and a filter over time, which we do not have.

### The idea of our own

A sample hides more than its thickness when it belongs to a surface that goes on. The method finds out in two ways:

1. Two samples in a row that are close in depth belong to one surface, and hide everything between them.
2. Otherwise, the normal of the sample gives its plane. Where the plane passes **behind** the sample before it, the surface may go on unseen, and is taken to do so. Where it would pass **in front**, it would be seen there. So it ends, and only its thickness counts.

Two smaller changes matter as well. The bits are spread so that each stands for the same part of the integral of GTAO, so that counting them needs no further weights. And samples are moved into the slice in parallel to the surface, so that a flat floor never hides itself.

We do not know whether others have published the same. The sources that were read do not have it.

### Against the criteria

| Criterion | Result |
|---|---|
| Closeness to the reference | C is better than candidate 0 in every scene, and has the lowest average. A is better in one scene |
| Thin things | 3.6% before, 2.0% now |
| Baseline is right | Met, see above |
| Time | See `devlog/status/rendering.md`, where the times of all passes are |
| Motion | **Not measured.** Waits for the camera paths of REQ-RND-019 |
| Platforms | Fragment shaders and no storage textures, so the base level is enough |
| Large radius | Not measured |
| What comes after | Bent normals, occlusion of reflections and directional light can come from the same bits. Not done |

## Ideas of our own

For after the comparison, each to be measured against the better of A and B:

- **A thickness that is not a constant.** Partly done, see above. Both sources name it as the open problem. The engine knows more than the depth buffer: the size of an object, or the depth of its back from a second cheap pass. The gain has to pay for the pass.
- **One denoiser for several effects.** The authors of GTAO say that the denoising can be shared with other effects at half resolution, such as reflections.
