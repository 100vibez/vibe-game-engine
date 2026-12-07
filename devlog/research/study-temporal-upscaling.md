# Study: Temporal Upscaling

| Field | Value |
|---|---|
| State | Proposal. Quality is not measured yet: that needs the first work item |
| Started | 2026-12-08, issue #275, part of #268 |
| Rule | [ADR-0005](../../docs/decisions/ADR-0005-choosing-rendering-techniques.md), [ADR-0007](../../docs/decisions/ADR-0007-rendering-standards.md) |

## Question

Which way of drawing at a lower size and reconstructing at full size gives a picture equal to temporal anti-aliasing at full size, on every platform of the engine, and how much time does it save?

## Today

- **Temporal anti-aliasing** (`shaders/temporal.wgsl`, `pass/temporal_pass.rs`) works on light before tone mapping. It reads a 3×3 neighbourhood of the current frame and weights each sample by its distance from the middle of the pixel, `exp(-5 d²)`. It limits the history to the variance of the neighbourhood in YCoCg, reads the history with Catmull-Rom, and takes the motion of the closest depth. The input and the output have the same size.
- **Jitter**: Halton (2, 3), 16 places (`vibe-engine/src/render/state.rs`).
- **`config.output.scale`** draws the whole frame at a lower size. Nothing reconstructs it, so it is only a test setting.
- **No bias of the detail level of textures.** `wgpu` samplers have no such field, so a bias has to be given in the shaders (`textureSampleBias`).

## 1. Sources

| Source | Read |
|---|---|
| AMD: FidelityFX Super Resolution 2, [README](https://github.com/GPUOpen-Effects/FidelityFX-FSR2), MIT license | Whole README. Shaders not read |
| Yang, Liu, Salvi, 2020, Computer Graphics Forum 39(2), Eurographics state of the art report, [PDF](http://behindthepixels.io/assets/files/TemporalAA.pdf) | Section 3.1 (jitter, bias), section 5 (upsampling) |
| Karis, 2014, SIGGRAPH course *Advances in Real-Time Rendering* | Text of all slides. The base of our TAA. Has no upscaling |
| AMD: [FidelityFX Super Resolution 1](https://gpuopen.com/fidelityfx-superresolution/) | Product page, as a summary |

### What they establish

**Temporal upscaling is temporal anti-aliasing on a larger grid.** The output pixel gathers the input samples near it, weighted by their distance to it, and the weight of the best one says how much the frame may change the history (Yang et al. 2020, eq. 7, 9, 10). Any ratio of sizes works. At a ratio of 2, a given output pixel gets a sample close to it only every fourth frame, so the history carries more.

| Fact | Value | Source |
|---|---|---|
| Places of the jitter | `ceil(8 n²)` for a ratio `n` per side: 18 at 1.5, 32 at 2 | FSR 2 |
| Bias of the texture detail | `log2(render / display) - 1`: -1.58 at 1.5, -2 at 2. A smaller bias is often preferred | FSR 2; Yang et al. 2020 |
| Before upscaling, at render size | Lighting, reflections in screen space, ambient occlusion, denoisers | FSR 2 |
| After, at display size | Bloom, tone mapping, depth of field, motion blur, grain | FSR 2 |
| Ratios offered | 1.5 (quality), 1.7, 2.0, 3.0 per side | FSR 2 |
| Cost at 1920×1080 | 0.2 ms on a high-end card, 1.1 to 1.3 ms on an RX 590 | FSR 2 |
| Thin details | A separate "lock" keeps wires and fences that a 3×3 test would reject | FSR 2 |
| Failure | A 3×3 neighbourhood of input pixels covers more than 3×3 output pixels: the limits of the history are too wide, so ghosts. Fixes: a smaller neighbourhood chosen by the place of the sample, or the nearest 2×2 | Yang et al. 2020 |
| Spatial upscaling | No history: cannot rebuild detail smaller than a pixel. Needs an anti-aliased input, runs after tone mapping | FSR 1 |

## 2. What it saves

`vibe-benchmark sponza` on an RTX 2080 Super (Vulkan, driver 615.78.08), every effect on, with `config.output.scale` set for the whole frame. One run each, so the differences of 5 to 15% between runs apply (see the README of the benchmark). This is the upper limit of the gain: the passes after upscaling stay at full size in the real thing.

| Scale per side | Pixels | FPS | Slowest 1% | Time of a frame |
|---|---|---|---|---|
| 1.0 | 100% | 187 | 148 | 5.4 ms |
| 0.77 | 59% | 257 | 196 | 3.9 ms |
| 0.67 | 45% | 296 | 228 | 3.4 ms |
| 0.58 | 34% | 329 | 241 | 3.0 ms |
| 0.5 | 25% | 371 | 269 | 2.7 ms |

| Pass | 1.0 | 0.5 |
|---|---|---|
| Shadows | 1.94 ms | 1.90 ms |
| G-buffer | 0.90 | 0.62 |
| Hierarchical depth | 0.80 | 0.63 |
| Opaque lighting | 1.19 | 0.52 |
| Reflections in screen space | 0.99 | 0.50 |
| Ambient occlusion | 0.64 | 0.43 |
| TAA | 0.56 | 0.31 |
| Bloom | 0.44 | 0.40 |

- **At 0.67 per side the frame takes 37% less time.** At 0.5, half.
- **Shadows do not change** (they do not depend on the size of the screen) and are a third of the frame at 0.5. Upscaling makes them the largest cost.
- On this card and this scene the engine does not need upscaling today: it is far above 60 FPS. The gain matters for the features of #268 that cost more per pixel (rays for indirect light and reflections), and for weaker cards.

## 3. How quality has to be measured

A picture at rest shows little: TAA and upscaling converge there. The hard cases are motion, thin lines, edges that appear, and textures with fine detail. `vibe-reference` has no moving camera ("Not there yet" in its README).

**Proposal:** a sequence of the path of `vibe-benchmark`, where every frame is compared with the same frame drawn by the engine at full size with 16 samples per pixel and no TAA. The mean FLIP over the frames, and the worst frame. Measured for TAA at full size and for each ratio of upscaling. The path tracer is not needed: the question is how close the reconstruction is to the full picture of the engine, not how close the engine is to physics.

## 4. Options

| | A. Our own temporal upscaling | B. Spatial upscaling after TAA | C. Port an open upscaler (FSR 2) |
|---|---|---|---|
| Idea | Our TAA writes a larger grid than it reads | TAA at low size, then a sharp filter to full size | Its shaders, translated to WGSL |
| Detail below a pixel | Rebuilt over frames | Lost | Rebuilt over frames |
| Platforms | All of `wgpu` | All | All, after the translation |
| Work | Medium: changes to one pass, the jitter, a bias in the material shaders, the sizes of the frame | Small | Large: 6 passes, its own interfaces. Its license (MIT) allows it |
| Fits our TAA | It is our TAA | Keeps it | Replaces it |
| Risk | Ghosts from the wide neighbourhood (see sources) | Quality: FSR 1 itself says its ratio 2 is visibly worse | Size and upkeep of foreign code |

Vendor upscalers that need their own libraries are not possible through `wgpu` and are left out.

## 5. Proposal

**Option A**, measured against B, which is cheap enough to build as the baseline it has to beat.

The work, as issues under #268:

1. **A moving sequence in `vibe-reference`** (section 3). First, so that every later step has a number. It also gives TAA at full size its first measure in motion.
2. **Two sizes in the frame.** Passes up to TAA at render size, those after it (exposure, bloom, tone mapping, the interface) at display size. With the ratio 1 nothing changes, which the tests of pictures check (REQ-RND-031).
3. **The temporal pass upscales.** Weights by distance to the output pixel, a confidence from the best weight, a neighbourhood that depends on the place of the sample, jitter of `ceil(8 n²)` places.
4. **Bias of texture detail** in the material shaders.
5. **Spatial baseline** (option B), measured once, kept only if it wins somewhere.

**Requirements to propose with step 3:** a setting of the ratio from 1.0 to 0.5 per side; quality in motion within a limit of TAA at full size (the limit set from the first measurement of step 1); the cost of the upscaling pass at 1920×1080 on the reference card. Numbers are written after they are measured, as ADR-0007 asks.

## Not answered

- How large the ghosts of option A are on Sponza: only step 1 can say it.
- Whether the history is kept at display size in 16-bit floats (8 MB more at 1920×1080) or packed.
- Thin details: whether the "lock" of FSR 2 is needed, or the neighbourhood by place of sample is enough.
