# SSR Integration Plan

_Status: Draft_  
_Source files_: `crates/vibe-renderer/src/ssr.rs`, `crates/vibe-renderer/src/post_process.rs`, `crates/vibe-engine/src/auto_render.rs`, `crates/vibe-renderer/src/pbr_pipeline.rs`, `crates/vibe-renderer/src/hdr_target.rs`

## What SSR Currently Does
- `SsrPipeline` (compute) traces reflections in half-resolution HDR space using the current HDR color, a depth texture, and a world-space normal texture. It writes `Rgba16Float` (`rgb=reflection`, `a=confidence`).
- `SsrCompositePipeline` blends that reflection texture back into the HDR scene before downstream effects (TAA → Bloom → Tonemapping).
- `PostProcessPipeline` already owns both pipelines plus settings (`PostProcessSettings::ssr_enabled`, `ssr_settings`) and exposes `apply_with_ssr` that expects:
  - `depth_view`: linearized depth texture
  - `normal_view`: world-space normals
  - `camera`: `SsrCameraUniform` (view/projection/inverse matrices, camera position, near/far)
- The auto-render path never calls `apply_with_ssr` and we never output a normal buffer, so SSR sits unused.

## Integration Strategy

### 1. Produce World-Space Normal Buffer
1. **Augment render targets**  
   - Extend `HdrRenderTarget` or introduce a `GBuffer` helper to allocate an auxiliary `normal_texture` (e.g., `Rgba16Float`, storing `xyz = world normal`, `w = roughness` or intensity) plus a `TextureView`. Maintain resize/recreate logic alongside the HDR color/depth textures.
   - Add the new view to `AutoRenderState` so render passes and post-process stages can access it.

2. **Modify PBR pipeline to write normals**  
   - Update `PbrPipeline` to support two color attachments when SSR (or other screen-space effects) are enabled. The second attachment should output the world-space normal from the fragment shader (after normal maps), optionally packing extra metadata (roughness or reflectance) for SSR heuristics.
   - Decide on a toggle: either always bind the normal attachment (simpler) or compile two pipeline variants (`with_gbuffer`, `single_target`). Always-on MRT is acceptable for phase one.
   - Update WGSL (`PBR_FORWARD_SHADER`) to output to an additional `@location(1)` color target, writing normalized `vec3` and storing roughness or view-space depth in the alpha channel for future denoisers.

3. **Hook into render pass**  
   - When beginning the PBR render pass (and the clear pass in the “no entities” branch), supply the normal attachment alongside the HDR color attachment so the GPU writes both buffers per draw.

### 2. Feed SSR with the Required Inputs
1. **Depth**: reuse `HdrRenderTarget.depth_view`.
2. **Normals**: pass the new normal view.
3. **Camera uniform**: compute `SsrCameraUniform` every frame using the same view/projection (after jitter) and known camera near/far planes:
   - Extend `render_frame`’s camera collection to return `near` and `far`.
   - After applying TAA jitter, build `SsrCameraUniform::new(view, jittered_projection, camera_position, near, far)`.
4. **Settings plumbing**: ensure `RenderSettings.post_processing.ssr_enabled` and `ssr_settings` propagate from user code to `AutoRenderState.post_process.settings`.

### 3. Invoke SSR at the Right Point in the Pipeline
1. **Auto-render integration**  
   - Replace the unconditional `post_process.apply(...)` call with logic that selects:
     - `apply_with_ssr` when `post_process.settings.ssr_enabled` _and_ both `depth_view`/`normal_view` exist.
     - Fallback to `apply` otherwise.
   - Provide the freshly built `SsrCameraUniform` and the HDR target’s depth/normal views.
   - Allow optional motion vectors to continue flowing into the TAA stage (future work: supply actual motion textures once available).

2. **Resource management**  
   - When resizing the window, resize the normal texture alongside the HDR/depth textures and update any bind groups referencing it.
   - When toggling SSR on/off at runtime, ensure the post-process pipeline and render pass attachments reconfigure safely (e.g., keep the normal RT allocated but skip the compute/composite when disabled to avoid re-creating pipelines mid-frame).

### 4. API & Settings Exposure
1. **Renderer settings**  
   - `RenderSettings` already embeds `PostProcessSettings`; expose convenient helpers in `vibe-engine` (e.g., `RenderSettings::enable_ssr(bool)`).
   - Surface SSR toggles in the editor UI and/or examples so users can verify the effect.
2. **Docs**  
   - Document SSR requirements (depth + normal buffers, limitations such as screen-space only, fallbacks for misses).
   - Update devlog status after implementation.

### 5. Validation & Testing
1. **Visual test scene**: create/update an example (e.g., `examples/ibl-demo`) to run with SSR enabled, verifying reflections respond to moving objects.
2. **Regression checks**:
   - Confirm non-SSR path still renders correctly (normals attachment writing but unused).
   - Ensure resizing and toggling SSR doesn’t crash (watch for bind group mismatches).
   - Profile cost to tune default settings (likely half-resolution, 64 steps).

### Future Enhancements
- Feed the SSR confidence mask into TAA/reactive masks to avoid ghosting.
- Add denoising and roughness-aware fallbacks (blend with IBL based on SSR confidence).
- Share the normal/roughness buffer with future effects (SSAO, SSGI) to avoid duplicate MRTs.

_Next step_: Implement the normal render target + shader outputs, then wire `AutoRenderState` to call `apply_with_ssr`.
