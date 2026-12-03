# Render Engine Roadmap (Consolidated)

Single source of truth for render-engine work across `crates/vibe-engine` and
`crates/vibe-renderer`. Supersedes:
`devlog/roadmap/rendering.md`,
`devlog/roadmap/renderer-overhaul-plan.md`,
`devlog/roadmap/renderer-phase2-plan.md`,
`devlog/roadmap/pass-implementation-plan.md`.

The proposed [Renderer Design](../../docs/rendering/design.md) has a new order of work. Once it is
accepted, that order replaces the phases below.

For what works today and for known problems, see [rendering status](../status/rendering.md).

**Last updated:** 2026-12-03

---

## Next Phases

### Phase 0: Render Graph Parity and Validation

Done:
- [x] Automated tests for every feature, run in CI (`crates/vibe-engine/tests/render_features/`).

Open:
- [ ] Build debug passes only when a debug view is on.
- [ ] Report missing pass inputs and resource hazards.

### Phase 1: G-Buffer and Motion Vectors

Done:
- [x] Normals, roughness and reflectance for SSAO and SSR.
- [x] Motion vectors for camera movement, and TAA that uses them.

Open:
- [ ] Motion vectors for moving objects.

### Phase 2: Picture Quality

Done:
- [x] SSR that follows the material and replaces the sky reflection where a ray hits.
- [x] Debug views that match the picture, and the correct mip range for sky reflections.
- [x] SSAO quality tiers and a blur that respects edges.
- [x] Point and spot light shadows.
- [x] Directional shadows that stay still while the camera moves.
- [x] Normal maps that follow the glTF convention, and mipmaps for textures.

Open:
- [ ] Materials and textures from model files (REQ-RND-009 to REQ-RND-012).
- [ ] Skies from HDR images.
- [ ] Temporal accumulation for SSR.
- [ ] Shadows with holes for materials with an alpha cutoff.

### Phase 2b: Cost per Frame

- [ ] Skip objects outside the view.
- [ ] Keep GPU buffers and bind groups between frames.
- [ ] Keep passes and sky textures when the window is resized.
- [ ] A benchmark scene, so that changes can be measured.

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
