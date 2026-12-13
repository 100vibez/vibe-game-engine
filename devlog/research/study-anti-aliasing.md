# Study: anti-aliasing

Issue #290. Written 2026-12-09.

The questions were whether our TAA is correct, how it compares with current practice, and what to do
before temporal upscaling (#283).

## How it was measured

All measurements use `vibe-reference` on the development machine (RTX 2080 Super, Vulkan). The
score is FLIP: lower is better.

- **At rest:**
  - Scenes without textures (`sun-plastic`, `point-light`, `occlusion-objects`).
  - The reference is the same frame rendered at 4×4 the size and averaged down.
  - Textures do not matter in these scenes, so finer mip levels cannot bias the reference.
- **In motion (`vibe-reference motion sponza-full`, #288):**
  - The camera follows the first part of the benchmark path.
  - The reference for each measured frame is TAA held still for 64 frames at the same view.
  - Two numbers are reported:
    - **Error:** the mean FLIP of the measured frames against their references.
    - **Change:** the mean |ΔT − ΔR| of luminance between consecutive frames, as a part of the mean light. This is a simple flicker measure: it is zero when the picture changes exactly as the reference does.

The experiment code was not committed. It patched `motion.rs` and `temporal.wgsl` locally.

## Faults found and fixed (#292, PR #295)

1. **The history got darker in every frame.**
   - The history was stored in `rgba16float`. The write rounds toward zero, so every frame lost
     part of a step.
   - Once the change of a pixel was smaller than a step, mixing could not make it up. The
     history therefore settled lower the more frames it kept.
   - With a pure average of jittered samples, the error grew with the frames:

     | Frames | FLIP |
     |---|---|
     | 8 | 0.0082 |
     | 16 | 0.0097 |
     | 32 | 0.0120 |
     | 128 | 0.0182 |

   - Fix: store the history in `rgba32float`.
2. **A camera at rest seemed to move.**
   - Motion vectors came from a 32-bit inverse of the view-projection. With the camera still,
     they were 0.001–0.05 px instead of zero.
   - The history was therefore resampled every frame, and edges softened as frames went by.
   - Fix: one matrix, from this frame's clip space to the previous frame's, computed in f64.
     At rest it is exactly the identity.

| | Before | After | No anti-aliasing |
|---|---|---|---|
| `sun-plastic`, at rest, 64 frames | 0.0135 | 0.0065 | 0.0054 |
| `point-light`, at rest | 0.0070 | 0.0028 | 0.0025 |
| `occlusion-objects`, at rest | 0.0007 | 0.0008 | 0.0019 |
| `sponza-full` in motion, error | 0.0347 | 0.0282 | 0.0242 |

After the fix, the error at rest is the same at 8, 64 and 128 frames. This meets criterion 2 of
REQ-RND-021.

## What was checked and is correct

- **Jitter:** the Halton(2,3) sequence of 16 places has the right sign and units. Each frame
  moves the picture by the predicted sub-pixel offset.
- **History read:** the Catmull-Rom read of the history is exact at pixel centres.
- **Clipping at rest:** removing the variance clip changed nothing.

## Parameters in motion (after the fix, `sponza-full`)

| Variant | Error | Worst frame | Change |
|---|---|---|---|
| Current: falloff 5, 6 frames while moving, 1.0σ while moving | 0.0282 | 0.0328 | 0.0288 |
| Sample weights `exp(-2.29 d²)` (Karis 2014, Blackman-Harris fit) | **0.0274** | **0.0322** | **0.0244** |
| 16 frames while moving | 0.0401 | 0.0463 | 0.0406 |
| 32 frames while moving | 0.0462 | 0.0538 | 0.0464 |
| 1.5σ while moving | 0.0298 | 0.0353 | 0.0294 |
| 16 frames and 1.5σ | 0.0451 | 0.0533 | 0.0428 |
| No anti-aliasing (for comparison) | 0.0242 | 0.0254 | 0.0299 |

- **Wider weights help in motion.** They cut the flicker measure by 15%, below the 0.0299 without
  anti-aliasing. At rest they cost a little (`sun-plastic` 0.0065 → 0.0075, `point-light`
  0.0028 → 0.0031), because the picture is softer.
- **A longer history while moving makes everything worse.** The strict limits now in use are the
  best of those tried.
- **TAA in motion is still further from its reference than no anti-aliasing is (0.028 against
  0.024).** Part of this is the measure itself: the reference is TAA held still, which is
  softer than a single frame. The flicker measure is the fairer one, and there TAA wins only
  with the wider weights.

## Still open

1. **At rest, on smooth scenes, TAA is a little further from 16 samples than no anti-aliasing**
   (`sun-plastic` 0.0065 against 0.0054). So criterion 1 of REQ-RND-021 is not met.
   - Likely cause: the reference averages *after* tone mapping, while TAA averages light
     *before* it, weighted by 1/(1+luma) (Karis 2014).
   - The two agree only approximately at edges with high contrast.
   - The next check is to build the reference from `render_hdr` and average before tone mapping.
   - Done in #305: the cause was right, and it is not all of it. The rest is the softness
     chosen in #303, and a small fault, repaired in #575. Criterion 1 now names the weights of
     TAA, and is met. See
     [the plan and its results](plan-still-anti-aliasing.md).
2. **There is no mip bias for jittered textures.**
   - Karis 2014 and the FSR 2 manual both bias texture LOD, by −1 + log2(render / display) for
     upscaling.
   - `wgpu` samplers have no LOD bias, so it needs `textureSampleBias` in the material shaders.
   - This matters for TAAU (#283).
3. **The flicker measure is ad hoc.**
   - ColorVideoVDP (Mantiuk et al., SIGGRAPH 2024, open source, `pip install cvvdp`) predicts
     flicker and would be a recognised measure for comparisons. It needs a CUDA GPU or a slow
     CPU run.
   - FLIP has no temporal mode.

## Current practice (research, 2026-12)

- **Commercial upscalers are closed and cannot be called from wgpu:**
  - DLSS 4.5 and later.
  - FSR 4 and Redstone.
  - XeSS 2.
  - PSSR 2.
- **What is open and usable:**
  - FSR 3.1: MIT, HLSL. Its algorithm can be ported. It keeps the history in 16-bit floats
    with a reversible local tone map, and resamples with Lanczos-2.
  - k-DOP history clipping: Ikkala et al., SIGGRAPH Asia 2024, MIT-0.
  - Arm Neural Super Sampling.
  - Herveau, Piochowiak, Dachsbacher, *Minimal Convolutional Neural Networks for Temporal Anti
    Aliasing*, HPG 2023:
    - About 40k FLOPs per pixel.
    - 2.8 ms at 1080p on an RTX 3060, in TensorFlow FP32, unoptimised. The authors expect
      more than 6× from TensorRT.
    - `wgpu` 30 has `EXPERIMENTAL_COOPERATIVE_MATRIX`, which such a network could use.
- **Papers:**
  - No TAA paper at HPG, EGSR, I3D or SIGGRAPH 2024–2026 could be confirmed.
  - *Frozen History* (arXiv 2610.15752, Oct 2026, not peer reviewed) lists registration errors
    in learned upscalers. One of them, motion vectors that are not exact, is the second fault
    found here.

## Proposal

1. **Keep our TAA and fix it.** It is not fundamentally wrong: the two faults were in precision,
   not in the method. #295 fixes them.
2. **Change the sample weights to `exp(-2.29 d²)`**, as a small change with the measurements
   above. Keep 6 frames and 1.0σ while moving.
3. **Before #283 (TAAU):**
   - Settle open point 1, so that the reference matches how TAA averages.
   - Add the mip bias (open point 2).
4. **Base TAAU on the FSR 3.1 algorithm** (MIT), not on a network. Reconsider a small network
   (HPG 2023 style, cooperative matrices) only after TAAU works and its flicker is measured.
5. **Adopt ColorVideoVDP as the flicker measure** for the comparisons, beside FLIP.
