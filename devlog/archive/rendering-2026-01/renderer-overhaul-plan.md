# Renderer Overhaul Detailed Roadmap

> **Historical record.** The branch and tasks below belong to the January 2026 overhaul.
> Follow the [current rendering roadmap](../../roadmap/render-engine.md). [January 2026 collection](README.md)

**Version:** 1.0
**Created:** January 2026
**Branch:** `feature/renderer-phase2-overhaul`

> Status: superseded for active renderer overhaul tasks. Use
> `devlog/roadmap/render-engine.md` as the single source of truth.

---

This roadmap assumes the new render graph executor and pipeline config system are the
baseline. Each milestone defines scope, dependencies, deliverables, and validation.

## Completed Work (Current Overhaul)

- Render graph executor supports imports and execution with `GraphImports`.
- Pipeline builder emits a minimal graph with output/depth/hdr resources and clear-only passes.
- Swapchain output import is wired via placeholder import path.
- Graph pipeline rebuilds on resize and config changes.
- Temporal resource placeholders (motion vectors + history textures) created when temporal is enabled.
- Tests cover minimal graph build and temporal resource creation.
- Render graph now wires core pass nodes (skybox/opaque/transparent/bloom/tonemap/AA) with shared frame resources.
- Render graph path now prepares scene resources per frame (buffers + draw calls).
- Render graph pass resources now honor output scaling.
- Render graph FXAA path stages tonemap into LDR output before final AA.
- Opaque pass now loads depth to preserve depth prepass output.
- Render graph depth prepass now runs DepthPrepass and exposes `HIZ_PYRAMID` in PassResources.
- Depth prepass now renders depth-only geometry using camera/model uniforms.
- Pipeline config now exposes depth format and passes it through pass creation and depth targets.
- Render graph now allocates HiZ pyramid textures with mip chains and generates mips via compute.
- SSR pass now binds HiZ view + sampler and dispatches ray marching.
- HiZ debug view pass wired to settings (`debug_mode = HiZ`).
- Render graph is now the sole execution path (PassManager removed).
- Contact shadow sampling now uses scene depth instead of placeholder depth.
- Shadow map projections now apply WebGPU clip-space correction (CSM + single shadows).

## Milestone 0: Render Graph Integration Hardening (1-2 weeks)

**Goal:** Make graph execution a first-class, stable path for all examples.

**Dependencies:** RenderGraph executor (✅), pipeline builder (✅).

**Deliverables (status):**
- [x] Graph execution for swapchain output + depth/hdr attachments (minimal).
- [x] Resource import/export wiring for all example render targets (output/depth/hdr imports wired).
- [x] Render graph is the sole execution path (PassManager removed from engine/renderer).
- [x] Graph compilation validation: IO/usage checks added.
- [x] Graph compilation validation: barrier planning via read/write hazard ordering.
- [x] Runtime toggles: live rebuild on pipeline config changes.
- [x] Graph execution path populates PassResources from scene extraction.

**Validation (status):**
- [ ] Example parity: same frame output across all examples on render graph.
- [x] Zero missing import errors in examples (cargo check across all example crates with default graph pipeline).
- [x] Graph rebuild on resize + config change.
- [x] Resolve local example runtime linker failures (stale incremental artifacts fixed via `cargo clean`).

**Notes:**
- Local runtime failures were caused by stale incremental artifacts; `cargo clean` resolves the link errors. Full rebuild + runtime parity checks still pending.
- Smoke-run launched under render graph (short timeout, no parity diff captured): `simple-scene`, `post-processing-demo`, `ssr-demo`, `taa-demo`, `lighting-demo`, `ibl-demo`, `physics-demo`, `game-from-scene`, `material-showcase`, `stress-test`, `skybox-demo`, `normal-mapping-demo`, `emissive-demo`, `multi-light-demo`, `scene-test`, `all-features-demo`, `shadow-demo`, `fog-demo`, `contact-shadows-demo`, `csm-demo`.

## Milestone 1: Depth Prepass + HiZ Pyramid (1 week)

**Goal:** Establish depth prepass and hierarchical Z for occlusion/SSR.

**Dependencies:** Milestone 0.

**Deliverables (status):**
- [x] Depth prepass render pass + configurable output depth format (depth-only draw path wired).
- [x] HiZ generation compute pipeline (full mip chain) wired into graph resources (depth-only data pending).
- [x] HiZ resource residency + bind group layout (PassResources now exposes `HIZ_PYRAMID`).
- [x] Debug view of HiZ levels.

**Validation (status):**
- [ ] Depth prepass reduces overdraw in shader debug.
- [ ] HiZ max error within tolerance (<1% depth mismatch).

## Milestone 2: Cascaded Shadow Maps (2-3 weeks)

**Goal:** Directional lighting with CSM + stable filtering.

**Dependencies:** Milestone 1.

**Deliverables (status):**
- [x] Shadow atlas allocation and cascade packing (2x2 atlas layout).
- [x] Cascade split scheme (practical lambda).
- [x] Shadow pass per cascade + render graph integration (per-frame cascade update).
- [x] Shadow sampling in main lighting pass.
- [x] Wire ShadowPass outputs into PBR shadow bind group (atlas + CSM uniform).
- [x] Debug views for cascades and atlas.
- [x] CSM texel snapping for stable shadow projection.
- [x] Screen-space cascade debug overlay (depth + CSM uniform).

**Validation (status):**
- [x] Shadows render in `shadow-demo` after clip-space correction.
- [ ] Stable shadows on camera movement (no swimming).
- [ ] <2ms shadow pass on target scenes.
- [ ] Smooth cascade blend zones.

## Refactoring Assessment Action Plan (January 2026)

**Goal:** Close validation gaps, reduce boilerplate, and tighten debug tooling while keeping the RenderGraph path stable.

### Phase A: Validation & Parity Harness (short-term, parallelizable)
- [x] Add a render parity checklist for the 20 example scenes (baseline screenshots or render hashes).
- [x] Implement a headless/screenshot capture path for RenderGraph output in examples.
- [x] Add validation mode that asserts required resources are present per pass (debug-only).

### Phase B: Pass Lifecycle & Resource Plumbing (mid-term)
- [ ] Introduce a pass registry to centralize `Node` construction and caching (remove per-pass `Arc<Mutex<Option<N>>>` boilerplate).
- [ ] Replace manual `update_pass_resources` with a typed resource registry and a declarative mapping table.
- [ ] Document resource contracts for `resources::*` (writer + reader ownership).

### Phase C: Debug Pass Gating (mid-term)
- [ ] Gate `hiz_debug` and `shadow_debug` passes behind `debug_mode` checks during graph build.
- [x] Add a distinct debug mode for the shadow atlas view (separate from cascade overlay).

### Phase D: Barrier & Sync Verification (ongoing)
- [ ] Add a graph debug report that prints inferred read/write hazards and execution order.
- [ ] Add a GPU capture checklist for barrier correctness on a representative scene.

## Milestone 3: Clustered/Tiled Lighting (2-3 weeks)

**Goal:** Scale to 1000+ lights with GPU-driven clustering.

**Dependencies:** Milestone 1.

**Deliverables (status):**
- [ ] Cluster grid definition + per-frame constants.
- [ ] Light culling compute pass.
- [ ] Light list buffers + indices per cluster.
- [ ] Shading integration with clustered light sampling.
- [ ] Debug visualization of cluster density.

**Validation (status):**
- [ ] Lighting perf stable with 1k lights.
- [ ] Cluster occupancy within expected bounds.

## Milestone 4: Screen-Space Reflections (2-3 weeks)

**Goal:** High-quality SSR with temporal stability.

**Dependencies:** Milestone 1 (HiZ), TAA (✅).

**Deliverables (status):**
- [ ] HiZ ray marching SSR pass (half-res + upscale).
- [ ] Per-pixel thickness + max distance controls.
- [ ] TAA integration for SSR history.
- [ ] Fallback blending with IBL.

**Validation (status):**
- [ ] Reflection stability under motion.
- [ ] SSR cost <2ms at target resolution.

## Milestone 5: Volumetrics (2-3 weeks)

**Goal:** Volumetric fog + lighting with temporal reprojection.

**Dependencies:** Milestone 2 (shadows) and 3 (lights).

**Deliverables (status):**
- [ ] Froxel grid and scattering integration.
- [ ] Volumetric shadowing from CSM.
- [ ] Temporal accumulation with history buffer.
- [ ] Dithering + noise integration.

**Validation (status):**
- [ ] Stable volume under camera motion.
- [ ] Independent quality/perf settings.

## Milestone 6: Cinematics + Post (2-3 weeks)

**Goal:** Filmic presentation and camera effects.

**Dependencies:** Milestone 1 (depth), TAA (✅).

**Deliverables (status):**
- [ ] Depth of Field (gather + bokeh).
- [ ] Motion blur (velocity buffer + reprojection).
- [ ] Auto exposure + filmic tonemap tuning.
- [ ] Bloom + glare refinements.

**Validation (status):**
- [ ] DOF on high-frequency geometry (no halos).
- [ ] Exposure converges within 0.5s.

## Milestone 7: Pipeline Modularity + Live Editing (2-4 weeks)

**Goal:** Real-time pipeline reconfiguration with safe hot-reloads.

**Dependencies:** Milestone 0.

**Deliverables (status):**
- [ ] Hot-reload render graph and pipeline settings.
- [ ] Live toggle for passes and quality tiers.
- [ ] Versioned pipeline cache + rollback on failure.
- [ ] UI/editor hooks for pipeline config.

**Validation (status):**
- [ ] No crash on live switch between presets.
- [ ] Resource leak checks pass under live toggles.

## Milestone 8: Performance + Validation (ongoing, finalize in 2-3 weeks)

**Goal:** Ensure stability, determinism, and performance targets.

**Dependencies:** All prior milestones.

**Deliverables (status):**
- [ ] Render test suite for graph pass order and outputs.
- [ ] GPU capture scripts and perf baselines.
- [ ] Validation layers for resource lifecycle and barriers.
- [ ] Documentation + example updates.

**Validation (status):**
- [ ] Consistent output across backends.
- [ ] Perf budgets documented and met.
