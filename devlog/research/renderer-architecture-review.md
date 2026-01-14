# Renderer Architecture Review (vibe-engine + vibe-renderer)

Date: 2026-01-XX
Scope: `crates/vibe-engine/`, `crates/vibe-renderer/`
Method: code review + external references from Unity SRP Render Graph docs, Unity HDRP TAA/SSR docs, Bevy render graph source comments, and Microsoft D3D12 indirect drawing docs.

## Executive Summary

We are aiming for a state-of-the-art renderer with no compromises, no implicit assumptions, and full real-time configurability. Under that bar, the current system is a transitional architecture: it has modular passes, a render graph executor, and GPU-driven infrastructure, but it does not yet enforce the hard contracts that modern renderers require (explicit IO, dependency compilation, resource lifetime management, and runtime pipeline configurability). The result is predictable: advanced passes often execute in isolation, critical resources are missing, and the engine cannot be configured early enough to build the correct pipeline.

This document defines a complete overhaul proposal that replaces ad-hoc orchestration with a unified Render Graph Executor and a dynamic pipeline configuration system that can be modified at runtime. It also describes the required refactors across engine integration, resource management, shader pipelines, and validation tooling to make the renderer modular, configurable, and future-proof.

## External Baseline (What Modern Pipelines Expect)

From Unity’s SRP Render Graph documentation:
- Render graph models passes and dependencies, compiles passes, removes unused passes, and computes resource lifetimes and synchronization. [RG1]
- Resources are handled via graph-managed handles; transient resources are allocated just before first write and released after last read; passes must declare read/write resources. [RG1][RG2]

From Unity HDRP documentation:
- TAA requires motion vectors and history buffers. [AA1]
- SSR uses the screen’s depth and color buffers. [SSR1]

From Bevy render graph comments:
- The graph runner executes nodes in correct order based on edges. [Bevy1]

From Microsoft D3D12 docs:
- GPU-driven rendering uses indirect drawing via GPU-populated command buffers (ExecuteIndirect). [DX1]

## Architecture Decision Audit (Questioning Key Choices)

### 1) Pass orchestration via name-based priority
- Current: PassManager removed; RenderGraph compilation now determines execution order.
- External: Render graphs compute order from dependencies and can cull unused passes. [RG1][Bevy1]
- Impact: ordering now tracks graph structure; remaining risk is implicit IO contracts.
- Verdict: Tighten explicit IO declarations and validation.

### 2) Resource lifetime & ownership
- Current: `PassResources` manually populated; many passes allocate private textures without sharing outputs.
- External: Graph-managed transient resources with explicit read/write contracts. [RG1][RG2]
- Impact: depth/HiZ/shadow outputs never surface to downstream passes.
- Verdict: Centralize resource ownership under the graph.

### 3) Temporal AA integration
- Current: AA pass expects LDR output but tonemap writes to surface; TAA pipeline not executed; no motion vectors.
- External: TAA needs motion vectors and history. [AA1]
- Impact: TAA settings are inert.
- Verdict: Add motion vectors + history management and enforce AA data flow.

### 4) SSR/SSAO requirements
- Current: SSR/SSAO expect normals/roughness/HiZ that are not produced in forward path.
- External: SSR uses depth + color buffers; quality SSR uses surface data. [SSR1]
- Impact: passes skip silently.
- Verdict: Provide minimal G-buffer or auxiliary outputs.

### 5) Shadow pass outputs not consumed
- Current: shadow atlas rendered but PBR passes bind defaults.
- External: pass outputs must be passed via declared resources. [RG1]
- Impact: shadows appear broken.
- Verdict: register shadow outputs in shared resource registry.

### 6) Multiple pipeline layers
- Current: RenderGraph is the sole execution path; legacy post_process/render_world paths still exist.
- External: render graph is the pipeline authority. [RG1][RG2]
- Impact: integration drift and unclear API surface.
- Verdict: consolidate to a single orchestration layer.

### 7) GPU-driven path not integrated
- Current: GPU scene + culling + indirect draw exist but unused in ECS extraction.
- External: GPU-driven rendering is standard via indirect draws. [DX1]
- Impact: CPU submission bottleneck remains.
- Verdict: integrate GPU-driven path after resource contracts are stable.

## Overhaul Proposal (No-Compromise Architecture)

### A) Unified Render Graph Executor (Mandatory)
**Goal**: make the render graph the source of truth for pass ordering, resource lifetimes, and sync.

**Core behaviors (non-negotiable):**
- Each pass declares inputs/outputs as graph resources (textures/buffers).
- Graph compilation performs:
  - Topological ordering
  - Resource lifetime analysis
  - Pass culling (unused outputs removed)
  - Barrier/state planning (graphics + compute)
- Graph execution allocates transient resources only when needed and reuses memory via aliasing.
- The compiled graph is a cacheable artifact, not a permanent pipeline:
  - It must be invalidated on topology/config changes and output size/format changes.
  - It can be persisted across frames only while descriptors remain stable.
- The graph supports late-bound imports (swapchain views, per-frame buffers) via placeholder handles
  that must be provided at execution time.

**Implementation changes:**
- Wrap each `Node` as a graph pass that declares explicit read/write resources.
- Replace `PassResources` with graph-managed resource handles and a minimal frame context (frame index, delta time, surface format).
  - Add a graph executor wrapper that owns the resource pool and rebuilds on invalidation.

**Why:** This is the baseline expectation in modern engines and matches external references. [RG1][RG2][Bevy1]

### B) Dynamic Pipeline Configuration System (Runtime Mutable)
**Goal**: allow pipeline composition and feature toggles at runtime with deterministic rebuilds.

**Design:**
- Introduce a `RenderPipelineConfig` resource that defines:
  - Enabled features (TAA, SSR, SSAO, bloom, shadows, etc.)
  - Quality tiers per feature
  - Output resolution policies (fixed, scale, dynamic)
  - Pass variants (forward/deferred/hybrid)
- Implement a `PipelineBuilder` that:
  - Translates config into a graph definition
  - Registers feature-specific passes
  - Validates required resource contracts
- Allow real-time updates:
  - Small parameter changes update pass parameters live
  - Structural changes (enable/disable passes) trigger graph rebuild

**Runtime behavior:**
- The render loop checks a `PipelineDirty` flag and rebuilds the graph on changes.
- Graph rebuild reuses caches where possible (pipeline state, shader modules).

### C) Explicit Resource Contracts + Validation
**Goal**: zero silent failures.

**Requirements:**
- Each pass declares required inputs/outputs.
- Graph validation rejects missing inputs and reports actionable errors.
- Runtime validation overlay shows:
  - Which passes were executed
  - Which resources were produced/consumed
  - Missing resource diagnostics

### D) Multi-Path Rendering (Forward + Deferred + Hybrid)
**Goal**: future-proof and no compromises.

**Approach:**
- Define multiple graph templates:
  - Forward+ (with minimal G-buffer for SSR/SSAO)
  - Deferred (full G-buffer)
  - Hybrid (forward transparent + deferred opaque)
- Config selects template at runtime.

### E) Temporal Pipeline as a First-Class System
**Goal**: temporal stability is core, not optional.

**Requirements:**
- Motion vectors produced every frame (camera + object motion).
- History resources stored and versioned per view.
- Jitter applied consistently to camera projection.
- All temporal effects (TAA, SSR, AO) read/write history through graph-managed resources.

### F) GPU-Driven Rendering Integration
**Goal**: scale to massive scenes.

**Requirements:**
- ECS extraction populates `GpuScene` buffers.
- GPU culling generates indirect draw commands.
- Render passes support indirect draws as a primary path.

### G) Shader & PSO Management
**Goal**: eliminate runtime stutter and ensure predictable pipeline rebuilds.

**Requirements:**
- Shader permutation system tied to `RenderPipelineConfig`.
- Pipeline cache keyed by feature set.
- Pre-warm critical pipelines during startup or graph rebuild.

### H) Render World Separation
**Goal**: deterministic render data and scalable multithreading.

**Requirements:**
- Maintain a dedicated render world (extract/prepare/queue/render stages).
- Render graph builds from render-world data only.

### I) Tooling and Debugging
**Goal**: observability at AAA scale.

**Required tools:**
- Render graph visualization (pass nodes, resource edges).
- GPU markers and pass timings.
- Frame dump hooks for validation and regression tests.

## Components That Should Be Refactored or Replaced

1) `PassResources` (replace with graph-managed handles + validation).
2) `setup_renderer` + `RenderState::new` (decouple config; pipeline built from runtime config).
3) `AA/TAA pipeline` (implement full temporal path with motion vectors and history).
4) `DepthPrepass` (must write into shared depth/HiZ resources).
5) `ShadowPass` + PBR passes (wire outputs explicitly through graph).
6) `post_process` and `render_world` legacy systems (deprecate or integrate into render graph).

## Immediate Corrections (Unblock Examples)

These are still valid, but must be framed as stopgaps until the full overhaul lands:
1) Tight explicit pass IO declarations and validation.
2) Shared depth/HiZ ownership.
3) Shadow atlas binding into PBR passes.
4) Actual AA path with LDR handoff or HDR AA before tonemap.
5) Minimal normal/roughness outputs.

## Phased Roadmap (Overhaul)

### Phase 0: Contracts + Validation (1-2 weeks)
- Implement required resource declarations and validation.
- Add debug overlay for missing resources.

### Phase 1: Render Graph Executor (2-4 weeks)
- Wrap existing passes as graph nodes.
- Migrate resource creation into graph.
- Remove name-based ordering.

### Phase 2: Dynamic Pipeline Config (2-3 weeks)
- Add `RenderPipelineConfig` resource and builder.
- Support runtime toggles + graph rebuild.

### Phase 3: Temporal + G-buffer (3-5 weeks)
- Implement motion vectors + history management.
- Add minimal G-buffer outputs.

### Phase 4: GPU-Driven Path (4-6 weeks)
- Integrate `GpuScene` and indirect draws into graph.
- Add GPU culling pass with indirect command buffers.

### Phase 5: Advanced Features + Tooling (ongoing)
- Render graph visualization and capture tools.
- Async compute scheduling (when supported).
- Feature tiers for platform scalability.

## Updated View of the Current State

The current architecture is a strong foundation but does not yet satisfy the requirements of a state-of-the-art engine with runtime configurability and uncompromised feature integration. The render graph module and GPU-driven infrastructure already exist; the highest-value work is to make them authoritative and eliminate parallel pipelines. Once dependency compilation, resource lifetimes, and temporal data flows are enforced, the engine will be both modular and future-proof.

## References

[RG1] Unity SRP Render Graph System (Unity Graphics repo)
- https://raw.githubusercontent.com/Unity-Technologies/Graphics/master/Packages/com.unity.render-pipelines.core/Documentation%7E/render-graph-system.md

[RG2] Unity SRP Render Graph Resources (Unity Graphics repo)
- https://raw.githubusercontent.com/Unity-Technologies/Graphics/master/Packages/com.unity.render-pipelines.core/Documentation%7E/render-graph-resources.md

[AA1] Unity HDRP Anti-Aliasing (Unity Graphics repo)
- https://raw.githubusercontent.com/Unity-Technologies/Graphics/master/Packages/com.unity.render-pipelines.high-definition/Documentation%7E/Anti-Aliasing.md

[SSR1] Unity HDRP Screen Space Reflection Override (Unity Graphics repo)
- https://raw.githubusercontent.com/Unity-Technologies/Graphics/master/Packages/com.unity.render-pipelines.high-definition/Documentation%7E/Override-Screen-Space-Reflection.md

[Bevy1] Bevy Render Graph source comments
- https://raw.githubusercontent.com/bevyengine/bevy/main/crates/bevy_render/src/render_graph/graph.rs

[DX1] Microsoft Direct3D 12 Indirect Drawing
- https://raw.githubusercontent.com/MicrosoftDocs/win32/docs/desktop-src/direct3d12/indirect-drawing.md
