# Renderer Overhaul Implementation Spec

> **Historical record.** The January specification and its [former task list](renderer-overhaul-plan.md) are both archived.
> See the [current renderer design](../../../docs/rendering/design.md) and [roadmap](../../roadmap/render-engine.md). [January 2026 collection](README.md)

Date: 2026-01-XX
Branch: `feature/renderer-phase2-overhaul`
Scope: render graph executor, runtime pipeline configuration, resource contracts, temporal system, GPU-driven path

> Note: This is a design/spec reference only. The single task list lives in
> `devlog/roadmap/renderer-overhaul-plan.md`.

## 1) Goals (Non-Negotiable)

- Single authoritative orchestration layer (render graph executor).
- Explicit pass IO contracts and validated dependency compilation.
- Runtime pipeline reconfiguration (feature toggles + quality settings) with deterministic rebuilds.
- First-class temporal system (motion vectors, history, jitter).
- GPU-driven draw submission path (indirect draws) as a primary mode.
- Modular, configurable, future-proof architecture.

## 2) High-Level Data Flow

```
[Main World]                [Render World]               [GPU]
     |                            |                        |
     | Extract (ECS)              |                        |
     v                            |                        |
+----------------+                |                        |
| Render Extract |                |                        |
+----------------+                |                        |
     |                            |                        |
     | Prepare/Queue              |                        |
     v                            v                        v
+------------------+     +-------------------+     +------------------+
| RenderWorld Data | --> | RenderGraph Build | --> | Graph Execute    |
+------------------+     +-------------------+     +------------------+
                                 |                        |
                                 | Compile + Validate     |
                                 v                        |
                           +-------------------+          |
                           | RenderGraph Exec  | ---------+
                           +-------------------+
```

Key: The graph build step consumes `RenderPipelineConfig` + RenderWorld data to assemble passes and resources. Compilation validates IO, computes order, and builds execution plan.

## 3) Runtime Pipeline Configuration

### 3.1 RenderPipelineConfig (core)

```rust
#[derive(Debug, Clone)]
pub struct RenderPipelineConfig {
    pub template: PipelineTemplate,
    pub features: FeatureToggles,
    pub quality: QualitySettings,
    pub output: OutputSettings,
    pub temporal: TemporalSettings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PipelineTemplate {
    ForwardPlus,
    Deferred,
    Hybrid,
}

#[derive(Debug, Clone, Default)]
pub struct FeatureToggles {
    pub shadows: bool,
    pub ssao: bool,
    pub ssr: bool,
    pub bloom: bool,
    pub taa: bool,
    pub fxaa: bool,
    pub gpu_culling: bool,
}

#[derive(Debug, Clone)]
pub struct QualitySettings {
    pub shadow_quality: ShadowQuality,
    pub ssao_quality: SsaoQuality,
    pub ssr_quality: SsrQuality,
    pub post_process_quality: PostProcessQuality,
}

#[derive(Debug, Clone)]
pub struct OutputSettings {
    pub scale: f32,
    pub hdr: bool,
    pub target_format: wgpu::TextureFormat,
}

#[derive(Debug, Clone)]
pub struct TemporalSettings {
    pub enabled: bool,
    pub jitter: JitterPattern,
    pub history_length: u32,
}
```

### 3.2 PipelineBuilder Interface

```rust
pub trait PipelineBuilder {
    fn build(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        config: &RenderPipelineConfig,
        world: &RenderWorldData,
    ) -> Result<CompiledPipeline, PipelineBuildError>;
}

pub struct CompiledPipeline {
    pub graph: vibe_renderer::graph::CompiledGraph,
    pub resources: PipelineResources,
}
```

Implementation note: the compiled graph should be wrapped by a runtime executor
that owns the resource pool and tracks frame index. Treat the compiled graph as
a cacheable artifact, not a permanent pipeline.

### 3.3 Rebuild Trigger

- `RenderPipelineConfig` changes set `PipelineDirty`.
- Render loop checks `PipelineDirty` and rebuilds compiled graph.
- The compiled graph is a cacheable artifact and must be invalidated on:
  - Pass topology changes (feature toggles, pipeline template changes)
  - Output size/format changes
  - Resource descriptor changes (history length, HDR format, MSAA)

## 4) Render Graph Executor

### 4.1 Pass IO Contracts

Each pass declares input/output resource handles:

```rust
pub struct PassIo {
    pub reads: Vec<ResourceHandle>,
    pub writes: Vec<ResourceHandle>,
}

pub trait GraphPass {
    fn name(&self) -> &str;
    fn io(&self) -> PassIo;
    fn record(&self, ctx: &mut GraphContext) -> Result<(), PassError>;
}
```

### 4.2 Validation Rules

### 4.3 Execution-Time Imports

- The graph must support late-bound imports for swapchain views and frame-specific buffers.
- `RenderGraph::import_texture_placeholder`/`import_buffer_placeholder` declare external handles
  without concrete views until execution time.
- The executor merges execution-time imports with graph-declared imports and errors on missing data.

- Every read must have a prior write or imported resource.
- Cycles are rejected at compile time.
- Passes with unused outputs are culled.

## 5) Temporal Pipeline

```
[Depth + Normal + Motion] --> [TAA Resolve] --> [History Update]
           |                       |                 |
           v                       v                 v
       [SSR/SSAO]             [ToneMap]         [History Buffers]
```

Requirements:
- Motion vectors computed for camera + objects.
- History buffers scoped per view; invalidated on resize or camera switch.
- Jitter applied consistently to camera projection.

## 6) GPU-Driven Rendering Path

```
[GpuScene Buffers] -> [GPU Culling Pass] -> [Indirect Draw Buffer] -> [Opaque/Shadow Pass]
```

Requirements:
- ECS extraction writes ObjectData + MaterialData into GPU buffers.
- Culling pass writes visible indices and indirect commands.
- Draw passes issue indirect draws when enabled.

## 7) Modules and Interfaces (Initial Scope)

### 7.1 New/Updated Modules

- `crates/vibe-renderer/src/pipeline_config.rs`
- `crates/vibe-renderer/src/pipeline_builder.rs`
- `crates/vibe-renderer/src/graph_exec/` (wrapper around `graph/`)
- `crates/vibe-engine/src/render/` (pipeline config injection)

### 7.2 Data Types

```rust
pub struct RenderWorldData { /* extracted renderable data */ }

pub struct PipelineResources {
    pub surface: ImportedTexture,
    pub depth: ImportedTexture,
    pub hdr: TransientTexture,
    pub motion_vectors: TransientTexture,
    pub history: [TransientTexture; 2],
}
```

## 8) Initial Implementation Targets (Phase 1)

- Introduce `RenderPipelineConfig` and validation.
- Create `PipelineBuilder` trait and a forward+ builder skeleton.
- Add tests for config validation and rebuild triggers.

## 9) Test Plan

- Unit tests for config validation.
- Graph compile tests for required inputs/outputs.
- Golden tests for pass ordering with feature toggles.

## 10) Milestones

1) Config + Builder skeleton
2) Render graph executor wrapper
3) Temporal data flow wiring
4) GPU-driven path integration
