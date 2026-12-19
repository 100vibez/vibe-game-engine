# Renderer Overhaul Workstreams

> **Historical record.** The January assignments and the [task list named below](renderer-overhaul-plan.md) are both archived.
> Find open work in the [rendering backlog](../../roadmap/rendering-backlog.md). [January 2026 collection](README.md)

This document tracks parallel implementation workstreams for the renderer overhaul.

> Status: superseded for active task tracking. Use
> `devlog/roadmap/renderer-overhaul-plan.md` as the single source of truth.

## Agent A: Render Graph Executor
- Integrate graph compilation into pass execution.
- Replace name-based ordering with dependency compilation.
- Add resource validation and diagnostics.
- Define compiled graph caching + invalidation rules (config/output/descriptor changes).
- Add executor wrapper owning the resource pool and frame index.

## Agent B: Pipeline Config + Builder
- Implement `RenderPipelineConfig` and validation.
- Add `PipelineBuilder` interfaces and config-driven graph construction.
- Wire runtime rebuild triggers.

## Agent C: Temporal + G-buffer
- Implement motion vectors and history resources.
- Add minimal normal/roughness outputs.
- Wire TAA/SSR/SSAO data flow.

## Agent D: GPU-Driven Rendering
- Integrate GPU scene extraction.
- Add GPU culling and indirect draw submission path.
- Provide feature toggles in `RenderPipelineConfig`.
