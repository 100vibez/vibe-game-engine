# SSR Demo Rendering Issue Analysis

> **Historical record.** This analysis concerns a fixed defect in the January 2026 demo. The renderer has since replaced that SSR code.
> See [how screen-space reflections work today](../../../../docs/rendering/post-processing.md#ssr). [January 2026 collection](../README.md)

## Summary

The artifacts in the SSR demo screenshot (stretched, repeated reflection patches on the floor)
point to a screen-space sampling problem rather than a missing/invalid ray hit.
The most likely immediate root cause is that SSR hit data is sampled with linear filtering,
which interpolates UVs and masks across pixels and produces invalid hit coordinates.
There are also several engine-wide inconsistencies in clip-space/depth handling and SSR quality
presets that can exacerbate or mask the issue.

## Findings (ordered by impact likelihood)

1) **SSR resolve samples hit UV and mask with linear filtering**
   - `crates/vibe-renderer/src/ssr/pipeline.rs` creates the SSR result sampler with
     `FilterMode::Linear`.
   - `crates/vibe-renderer/src/ssr/resolve.rs` binds `ssr_hit_uv` and `ssr_mask` as
     filterable textures and uses a filtering sampler.
   - `crates/vibe-renderer/src/shaders/ssr_resolve.wgsl` uses `textureSample` on both.
   - **Why this matters**: hit UVs are per-pixel positions; linear interpolation blends
     unrelated UVs (or blends valid hits with zeros), producing warped/streaked reflections.
   - **Matches screenshot**: the repeated "patch" pattern is consistent with interpolated
     UVs sampling unrelated parts of the scene color.

2) **Quality preset mismatch: "high" is still half-resolution**
   - `crates/vibe-renderer/src/ssr/settings.rs` sets `SsrSettings::high()` with
     `half_resolution: true`.
   - Unit tests and comments suggest high should be full-res (and the demo config
     says it uses full-res to debug stretching).
   - **Why this matters**: half-res SSR can exacerbate spatial discontinuities and make
     interpolation artifacts more visible, especially on smooth surfaces like a floor.

3) **Clip-space/depth convention is inconsistent across passes**
   - SSR raymarch reconstruction assumes OpenGL-style NDC z (`depth * 2 - 1`), while other
     shaders (e.g., SSAO) mix assumptions (some treat depth as 0..1, others remap to -1..1).
   - Camera projection uses `glam::Mat4::perspective_rh` with no OpenGL->WGPU conversion for
     the main camera, but shadows do apply `OPENGL_TO_WGPU_MATRIX`.
   - **Why this matters**: incorrect view-space reconstruction shifts ray origins and depth
     tests, producing wrong hit locations or false hits (visible as stretched reflections).
   - **Risk**: This is a systemic issue and can affect SSR, SSAO, contact shadows, motion
     vectors, and any screen-space effect.

4) **HiZ comments indicate reverse-Z, but code assumes standard depth**
   - HiZ reduction takes minimum depth (correct for standard depth). SSR comments mention
     reverse-Z but still use standard depth tests.
   - **Why this matters**: not the current root cause (depth compare uses `Less`), but
     this would break SSR immediately if reverse-Z is introduced later.

5) **SSR frame index never increments**
   - `SsrPass` stores `frame_index` but does not increment it.
   - **Why this matters**: with jitter enabled, it would be stuck at one sample, but
     this does not explain the current artifacts (jitter is disabled in the demo).

## Proposed Fixes

### A) Fix SSR hit UV and mask sampling (highest priority)

Use point sampling (or `textureLoad`) for `ssr_hit_uv` and `ssr_mask`.
Two compatible options:

Option 1: Non-filtering sampler and non-filterable textures
- Set the SSR result sampler to `FilterMode::Nearest`.
- In `SsrResolvePipeline`, define `ssr_layout` with
  `TextureSampleType::Float { filterable: false }` and
  `SamplerBindingType::NonFiltering`.
- Keep `textureSample` in WGSL (it will behave as nearest).

Option 2: Use `textureLoad`
- Bind SSR textures as non-filterable and compute integer pixel coordinates in
  `ssr_resolve.wgsl` using `textureDimensions` and `uv * size`.
- This guarantees exact, non-interpolated hit UVs.

### B) Correct the SSR quality presets and wiring

- Change `SsrSettings::high()` to `half_resolution: false`.
- Make `SsrSettings::ultra()` higher than high (e.g., more steps, full-res).
- Honor `RenderPipelineConfig.quality.ssr` in `pipeline_builder.rs` instead of
  hardcoding `SsrSettings::high()`.

### C) Normalize clip-space/depth conventions across the renderer

Pick one convention and enforce it consistently:

Path 1 (recommended for WGPU): Use 0..1 NDC depth everywhere.
- Multiply the camera projection by `OPENGL_TO_WGPU_MATRIX` before use.
- Update SSR/SSAO reconstruction to treat depth as 0..1 (no `* 2 - 1`).
- Update any shader that assumes OpenGL depth to match.

Path 2: Keep OpenGL-style clip space, but explicitly convert in shader.
- Apply the OpenGL->WGPU conversion on output or in shader, but do it consistently.

### D) Future-proof HiZ for reverse-Z (optional)

If reverse-Z is planned, update HiZ reduction to take `max` instead of `min` and
invert SSR depth comparisons accordingly.

## Validation Steps

1) Run `ssr-demo`, press `D` to cycle SSR debug modes:
   - Mask should be clean and stable without streaks.
   - Hit UV debug should show coherent gradients without hard discontinuities.
2) Toggle HiZ debug (`H`) to ensure the depth pyramid matches the main depth.
3) Compare SSR with `half_resolution` on/off to verify expected sharpness.
4) Validate SSR under motion (camera fly) to ensure no temporal smearing.

## Proposed Change Set (short list)

- `crates/vibe-renderer/src/ssr/pipeline.rs`: set SSR result sampler to nearest.
- `crates/vibe-renderer/src/ssr/resolve.rs`: use non-filtering sampler and
  non-filterable SSR textures in `ssr_layout`.
- `crates/vibe-renderer/src/ssr/settings.rs`: fix `high()` preset to full-res.
- `crates/vibe-renderer/src/pipeline_builder.rs`: use quality tier to select
  SSR settings instead of hardcoded `SsrSettings::high()`.
- (If choosing Path 1 above) apply `OPENGL_TO_WGPU_MATRIX` to the camera
  projection and adjust SSR/SSAO reconstruction accordingly.

