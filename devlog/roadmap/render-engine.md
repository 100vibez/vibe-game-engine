# Render Engine Roadmap (Consolidated)

Single source of truth for render-engine work across `crates/vibe-engine` and
`crates/vibe-renderer`. Supersedes:
`devlog/roadmap/rendering.md`,
`devlog/roadmap/renderer-overhaul-plan.md`,
`devlog/roadmap/renderer-phase2-plan.md`,
`devlog/roadmap/pass-implementation-plan.md`.

Last verified against code in `crates/vibe-engine/` and `crates/vibe-renderer/`.

---

## Current State (Verified in Code)

### Implemented and Wired in the Render Graph

- [x] Render graph core: compiler/executor, resource pool, `GraphImports`, transient textures.
- [x] Engine integration: render graph execution is the sole path; output/hdr/depth views imported.
- [x] Pass graph wiring: depth prepass, HiZ generation compute, skybox, opaque, transparent,
  SSAO, SSR, bloom, tonemap, AA, and debug passes (depth/HiZ/shadow/overdraw).
- [x] Depth prepass: Depth32Float, camera/model uniform binding, depth-only pass.
- [x] HiZ pyramid: mip chain generation (copy depth to mip 0 + reduce compute for mips 1+).
- [x] Shadows: shadow atlas, CSM split uniforms, shadow pass wiring, debug overlays,
  clip-space correction for WebGPU.
- [x] PBR forward shading with IBL; contact shadows use scene depth; fog binding exists.
- [x] Post-processing: bloom, tonemap, FXAA (with LDR staging when FXAA enabled).
- [x] Pipeline config: feature toggles, quality tiers, output scaling, depth format,
  temporal history allocations.

### Implemented but Not Fully Wired / Blocked

- [ ] TAA pipeline exists, but `AAPass` does not execute TAA; no motion vector producer pass.
- [ ] Motion vector textures are allocated but never written.
- [ ] SSAO/SSR passes depend on `normals` and `roughness` textures; no pass outputs these
  in the current forward graph, so SSAO/SSR skip at runtime.
- [ ] GPU frustum culling pipeline exists, but is not integrated into the render graph
  or draw submission; indirect draw path is not used in graph execution.
- [ ] `PipelineTemplate` (ForwardPlus/Deferred/Hybrid) exists but is not honored by
  the pipeline builder.
- [ ] HiZ occlusion culling is not implemented (HiZ used only for SSR today).
- [ ] Validation gaps: no parity capture/check for all examples; debug passes are always
  built instead of being gated at graph build time.

---

## Next Phases (Detailed)

## Feature Test Matrix (Examples + Flags)

- `examples/ssr-demo`: `ssr = true`, `taa = true` (SSR + HiZ + TAA stability)
- `examples/post-processing-demo`: `ssao = true`, `bloom = true`, `fxaa = true` (SSAO + post)
- `examples/taa-demo`: `taa = true` (motion vectors + TAA resolve)
- `examples/all-features-demo`: `shadows = true`, `ssao = true`, `ssr = true`,
  `bloom = true`, `taa = true` (full graph smoke)

### Phase 0: Render Graph Parity + Validation (short-term)

**Goal:** Make the graph path stable across all examples and reduce debug-only overhead.

Deliverables:
- [ ] Screenshot or hash-based parity checks for all examples.
- [ ] Debug pass gating at graph build time (only build when `debug_mode` requires it).
- [ ] Validation report for pass IO dependencies and resource hazards.
- [ ] A small debug report that prints pass order and read/write hazards.

Validation:
- [ ] Example output parity captured and reviewed.
- [ ] No missing import errors across all examples.

### Phase 1: GBuffer + Motion Vectors (short-term)

**Goal:** Provide missing inputs for SSAO/SSR and TAA.

Deliverables:
- [ ] GBuffer (or forward outputs) for `normals` and `roughness`.
- [ ] Motion vector generation pass and resource wiring (`motion_vectors`).
- [ ] TAA integration in `AAPass` using actual motion vectors and history.

Validation:
- [ ] TAA path renders and responds to camera motion without ghosting regressions.
- [ ] SSAO and SSR no longer skip due to missing resources.

### Phase 2: SSR/SSAO Production Quality (short-term)

**Goal:** Turn current SSR/SSAO into production-ready passes.

Deliverables:
- [ ] SSR resolve + temporal accumulation.
- [ ] SSR fallback blend with IBL and configurable thickness/max distance.
- [ ] SSAO quality tiers and blur improvements (edge-aware, depth-aware).

Validation:
- [ ] Stable reflections under motion; SSR cost under target frame budget.
- [ ] SSAO stable across depth discontinuities.

### Phase 3: GPU-Driven Rendering (mid-term)

**Goal:** Wire GPU culling and indirect draws into the graph path.

Deliverables:
- [ ] GPU frustum culling pass integrated with draw submission.
- [ ] Indirect draw command generation and consumption.
- [ ] Persistent GPU scene buffers for instances and mesh data.
- [ ] Optional HiZ occlusion culling integration.

Validation:
- [ ] GPU culling reduces draw counts in high-object scenes.
- [ ] Indirect draw path matches forward output for parity cases.

### Phase 4: Clustered/Tiled Lighting (mid-term)

**Goal:** Scale to 1000+ dynamic lights.

Deliverables:
- [ ] Cluster grid definition + per-frame constants.
- [ ] Light culling compute pass + cluster light lists.
- [ ] Shading integration for clustered light evaluation.
- [ ] Debug visualization of cluster occupancy.

Validation:
- [ ] Lighting performance stable with 1k lights.
- [ ] Cluster occupancy matches expectations.

### Phase 5: Volumetrics (mid-term)

**Goal:** Add volumetric fog and lighting.

Deliverables:
- [ ] Froxel grid, scattering integration, temporal accumulation.
- [ ] Volumetric shadowing from CSM.
- [ ] Dithering and noise controls.

Validation:
- [ ] Stable volumes under camera motion.
- [ ] Tunable quality/performance tiers.

### Phase 6: Cinematics + Post (mid-term)

**Goal:** Add filmic camera effects.

Deliverables:
- [ ] Depth of field (gather + bokeh).
- [ ] Motion blur (velocity buffer + reprojection).
- [ ] Auto exposure and filmic tuning.
- [ ] Bloom/glare refinements.

Validation:
- [ ] DOF without halos on high-frequency geometry.
- [ ] Exposure converges within target timeframe.

### Phase 7: Pipeline Modularity + Live Editing (mid-term)

**Goal:** Allow safe hot-reloads and configurable pipelines.

Deliverables:
- [ ] Hot-reload of graph and pipeline settings.
- [ ] Pass registry to reduce per-pass boilerplate.
- [ ] UI/editor hooks for pipeline toggles and quality tiers.
- [ ] Versioned cache with rollback on failure.

Validation:
- [ ] Live reload without crashes or resource leaks.
- [ ] Clean rollback when validation fails.
