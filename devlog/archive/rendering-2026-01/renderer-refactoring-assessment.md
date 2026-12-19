# Renderer Refactoring Assessment

> **Historical record.** The findings and completion estimates apply to the January 2026 overhaul branch.
> Check [rendering status](../../status/rendering.md) for current evidence and limitations. [January 2026 collection](README.md)

**Date:** January 12, 2026
**Branch:** `feature/renderer-phase2-overhaul`
**Reviewer:** Claude Code

---

## Overall Progress Summary

| Milestone | Status | Key Deliverables |
|-----------|--------|------------------|
| M0: Graph Integration | ~90% | Graph executor, PassManager removed, validation pending |
| M1: Depth Prepass + HiZ | ~80% | HiZ generation, validation pending |
| M2: CSM | ~70% | Core implementation, stability validation pending |
| M3-M8 | Not started | Clustered lighting, SSR, volumetrics, etc. |

---

## Strengths

### 1. Clean Architectural Foundation

- The `RenderPipelineConfig` -> `PipelineBuilder` -> `CompiledGraph` -> `GraphExecutor` flow is well-structured and provides clear separation of concerns.
- The type-safe `TextureHandle`/`BufferHandle` with generation counters prevents stale reference bugs.
- Config validation catches common errors (conflicting AA modes, invalid scale) at build time.

### 2. Proper Dependency Management

- Pass ordering via `read_buffer`/`write_buffer` synthetic dependencies ensures correct execution order without hardcoded priorities.
- The old `pass_priority` approach has been correctly replaced with graph-based ordering.

### 3. Temporal Infrastructure Ready

- History buffers, motion vectors, and jitter patterns are correctly stubbed when `temporal.enabled = true`.
- This sets up well for TAA/SSR temporal integration.

### 4. Good Test Coverage for Core Components

- Unit tests cover config validation, graph compilation, and resource descriptor factories.
- The `pipeline_builder.rs` tests verify minimal graph compilation and temporal resource allocation.

---

## Concerns & Risks

### 1. Validation Gap

Multiple "validation pending" items across Milestones 0-2:

- Example parity (same frame output on render graph)
- Depth prepass overdraw reduction
- HiZ error tolerance
- Shadow stability under camera movement

**Risk**: Without visual parity tests, regressions may go unnoticed.

### 2. Verbose Pass Callback Pattern

Location: `pipeline_builder.rs:573-614`

```rust
let node = Arc<Mutex<Option<N>>>;
// ... inside callback
let mut node_guard = node.lock().expect("...");
if node_guard.is_none() { *node_guard = Some(init(ctx)); }
```

This lazy initialization pattern is repeated for every pass. It's functional but adds cognitive overhead and lock contention potential.

### 3. Manual Resource Plumbing

Location: `update_pass_resources` (pipeline_builder.rs:616-683)

- Every resource (HDR, depth, HiZ, motion vectors) is manually checked and added to `PassResources`.
- Adding a new resource type requires updating this function—easy to miss.

### 4. Debug Passes Always Added

- `hiz_debug` and `shadow_debug` passes are added unconditionally to the graph.
- These should ideally be conditionally compiled or gated by a debug flag.

### 5. No Barrier Planning Verification

- The plan mentions "barrier planning via read/write hazard ordering" as complete, but there is no explicit barrier insertion visible in the executor.
- WebGPU handles some synchronization automatically, but explicit verification would be prudent for complex graphs.

---

## Technical Observations

| Aspect | Finding |
|--------|---------|
| Pass count (minimal config) | 9 passes — reasonable |
| HDR format | `Rgba16Float` — standard |
| HiZ format | `R32Float` with mip chain — correct for hierarchical Z |
| Thread safety | `Arc<Mutex<...>>` pattern used throughout — functional but could be optimized |
| Error handling | `log::warn!` on missing resources — acceptable for development, consider stricter in release |

---

## Recommendations

### 1. Prioritize Visual Parity Tests

- Before progressing to Milestones 3+, establish a baseline for all 20 examples listed in the roadmap.
- Consider screenshot comparison or render hash tests.

### 2. Consider a PassRegistry Abstraction

- Instead of inline `Arc<Mutex<Option<N>>>` per pass, a centralized registry could manage pass lifecycle, reducing boilerplate.

### 3. Conditional Debug Passes

- Gate `hiz_debug_pass` and `shadow_debug_pass` behind `#[cfg(debug_assertions)]` or a runtime `debug_mode` setting to reduce graph size in release builds.

### 4. Document Resource Contracts

- The `resources::*` constants (e.g., `HDR_COLOR`, `DEPTH`, `HIZ_PYRAMID`) should have clear ownership documentation—which pass writes, which reads.

### 5. SSR Milestone Timing

- SSR (Milestone 4) depends on HiZ being correct. Ensure Milestone 1 validation is complete before starting SSR integration.

---

## Summary

The refactoring is on a solid trajectory. The core architectural decisions (render graph executor, typed handles, configuration-driven pipeline builds) are sound. The primary gaps are **validation** and **testing infrastructure**—the code appears structurally correct, but visual/functional verification is incomplete.

The roadmap estimates are optimistic if validation tasks aren't parallelized with implementation. Establishing visual regression tests before tackling Milestones 3+ is recommended to avoid compounding undetected issues.

---

## Related Documents

- [Renderer Overhaul Plan](renderer-overhaul-plan.md) — January task list
- [Rendering Status](../../status/rendering.md) — Later verification notes
- [Overhaul Spec](renderer-overhaul-spec.md) — Design specification
- [Architecture Review](renderer-architecture-review-2026-01-11.md) — Historical context
