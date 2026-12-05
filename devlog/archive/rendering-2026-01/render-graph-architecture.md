# Render Graph Architecture Design

> **Status:** Research & Design
> **Author:** Vibe Engine Team
> **Date:** January 2026
> **Related:** [state-of-the-art-renderer.md](state-of-the-art-renderer.md), [renderer-gap-analysis.md](renderer-gap-analysis.md)

---

## Executive Summary

This document proposes replacing the current `auto_render` module with a proper **Render Graph** architecture based on industry-proven patterns from Frostbite, Unreal Engine, Unity, Bevy, and Godot. The goal is to create a clean, maintainable, configurable, and future-proof rendering pipeline.

**Key outcomes:**
- Industry-standard terminology and patterns
- Modular pass-based architecture
- User-configurable render pipeline
- Foundation for advanced features (async compute, GPU-driven rendering, deferred paths)

---

## Table of Contents

1. [Problem Statement](#1-problem-statement)
2. [Industry Research](#2-industry-research)
3. [Proposed Architecture](#3-proposed-architecture)
4. [Core Abstractions](#4-core-abstractions)
5. [Pass Inventory](#5-pass-inventory)
6. [Resource Management](#6-resource-management)
7. [Configuration & Extensibility](#7-configuration--extensibility)
8. [Migration Strategy](#8-migration-strategy)
9. [Future Considerations](#9-future-considerations)
10. [References](#10-references)

---

## 1. Problem Statement

### 1.1 Current Architecture: `auto_render`

The current rendering system lives in `crates/vibe-engine/src/auto_render/` and suffers from several issues:

```
auto_render/
├── mod.rs           # 26 lines - module exports
├── state.rs         # 427 lines - GOD OBJECT with all GPU resources
├── gpu_init.rs      # 601 lines - initialization sprawl
├── render_loop.rs   # 634 lines - hardcoded pass order
├── extraction.rs    # 200+ lines - ECS data extraction
├── uniforms.rs      # uniform structures
└── overlay.rs       # debug overlay
```

### 1.2 Specific Problems

| Problem | Description | Impact |
|---------|-------------|--------|
| **Unclear naming** | "auto_render" doesn't convey purpose | Confusing for new developers |
| **God object** | `AutoRenderState` holds 50+ fields | Hard to modify, test, extend |
| **Hardcoded order** | Pass order is implicit in function calls | Can't customize pipeline |
| **Mixed concerns** | Resource management, extraction, rendering intertwined | Tight coupling |
| **No standard terminology** | Doesn't use "pass", "phase", "node", "graph" | Misaligned with industry |
| **Shadow system scattered** | CSM code in 4+ files, never wired up | Incomplete features |
| **Not configurable** | Users can't modify render pipeline | Limited flexibility |

### 1.3 Concrete Example: CSM Shadows Not Working

The CSM (Cascaded Shadow Maps) implementation illustrates the problem:

- **CSM math**: 100% complete in `csm/cascade.rs`
- **CSM uniforms**: 100% complete in `csm/uniforms.rs`
- **CSM shader code**: 100% complete in `pbr_forward.wgsl`
- **CSM bind group slots**: Reserved (bindings 6-8)
- **CSM rendering**: **0% - Never integrated**

The `render_loop.rs` file never calls `CascadeSplits::calculate()` or renders cascade passes. The architecture made it easy to add components but hard to wire them together.

---

## 2. Industry Research

### 2.1 The Render Graph / Frame Graph Pattern

The **Render Graph** (or Frame Graph) has become the industry standard since Frostbite's 2017 GDC presentation. It represents the rendering pipeline as a **directed acyclic graph (DAG)** where:

- **Nodes** = Units of GPU work (passes)
- **Edges** = Dependencies between passes
- **Resources** = Textures, buffers managed by the graph

#### Key Benefits

| Benefit | Description |
|---------|-------------|
| **Automatic barriers** | Graph knows resource states, inserts optimal barriers |
| **Resource aliasing** | Transient resources can share memory |
| **Async compute** | Graph can schedule independent work on compute queue |
| **Visualization** | Easy to debug and visualize the pipeline |
| **Modularity** | Passes are self-contained, easy to add/remove |

### 2.2 Engine Survey

#### Frostbite (EA) - Frame Graph (2017)

The original production implementation, presented at GDC 2017 by Yuriy O'Donnell.

**Key concepts:**
- Passes declare inputs/outputs
- Graph compiles to optimal execution order
- Transient resources allocated from pools
- Async compute scheduling

```cpp
// Frostbite-style pass declaration
FrameGraphPass shadowPass;
shadowPass.input("scene_geometry");
shadowPass.output("shadow_atlas", TextureDesc{...});
shadowPass.execute([](RenderContext& ctx) {
    // Render shadows
});
```

#### Unreal Engine - Render Dependency Graph (RDG)

Unreal's implementation, now standard in UE4/UE5.

**Key concepts:**
- `FRDGBuilder` for graph construction
- Passes added with lambdas
- Resources are handles, not raw textures
- Automatic lifetime management

```cpp
// UE RDG style
FRDGTextureRef ShadowAtlas = GraphBuilder.CreateTexture(...);
GraphBuilder.AddPass(
    RDG_EVENT_NAME("ShadowPass"),
    PassParameters,
    ERDGPassFlags::Raster,
    [](FRHICommandListImmediate& RHICmdList) {
        // Render shadows
    }
);
```

#### Unity - Scriptable Render Pipeline (SRP) + Render Graph

Unity 6 uses Render Graph in both URP and HDRP.

**Key concepts:**
- `RenderGraph` class with `AddRenderPass<T>`
- Passes are generic classes
- Import/Create resources explicitly
- Automatic culling of unused passes

```csharp
// Unity Render Graph style
class ShadowPass : ScriptableRenderPass {
    public override void RecordRenderGraph(RenderGraph renderGraph, ...) {
        using (var builder = renderGraph.AddRenderPass<PassData>("Shadows", out var data)) {
            builder.UseTextureFragment(shadowAtlas, 0);
            builder.SetRenderFunc((data, ctx) => { /* render */ });
        }
    }
}
```

#### Bevy - Render Graph (Rust/wgpu)

Most relevant to Vibe as it's also Rust/wgpu based.

**Key concepts:**
- Separate "Render World" from main App World
- `Extract` → `Prepare` → `Queue` → `Render` stages
- Nodes implement `Node` trait
- Sub-graphs for 2D/3D/UI separation

```rust
// Bevy-style node
impl Node for ShadowPassNode {
    fn run(
        &self,
        graph: &mut RenderGraphContext,
        render_context: &mut RenderContext,
        world: &World,
    ) -> Result<(), NodeRunError> {
        // Render shadows
    }
}
```

**Bevy's architecture was inspired by Destiny's renderer** - a proven AAA game engine.

#### Godot 4 - Compositor + RenderingDevice

Godot uses a simpler model with explicit compositor control.

**Key concepts:**
- `CompositorEffect` callbacks at specific stages
- `RenderingDevice` abstraction over Vulkan/Metal/D3D12
- Less automatic than full render graph
- Good balance of simplicity and power

### 2.3 Common Patterns Across Engines

| Pattern | Frostbite | Unreal | Unity | Bevy | Godot |
|---------|-----------|--------|-------|------|-------|
| Graph-based | ✅ | ✅ | ✅ | ✅ | Partial |
| Passes as objects | ✅ | ✅ | ✅ | ✅ | ✅ |
| Resource handles | ✅ | ✅ | ✅ | ✅ | ✅ |
| Automatic barriers | ✅ | ✅ | ✅ | Manual | Manual |
| Async compute | ✅ | ✅ | ✅ | Planned | ❌ |
| Pass culling | ✅ | ✅ | ✅ | ❌ | ❌ |
| Memory aliasing | ✅ | ✅ | ✅ | ❌ | ❌ |

### 2.4 Terminology Standardization

| Our Term | Industry Standard | Description |
|----------|-------------------|-------------|
| ~~auto_render~~ | **Renderer** | The rendering system |
| ~~state.rs~~ | **RenderWorld** / **RenderResources** | Render-specific state |
| ~~render_loop~~ | **RenderGraph** | Pass orchestration |
| (implicit) | **Pass** / **Node** | Unit of GPU work |
| (implicit) | **Phase** | Category of drawables (Opaque, Transparent) |
| (implicit) | **View** | Camera or shadow view being rendered |

---

## 3. Proposed Architecture

### 3.1 High-Level Structure

```
┌─────────────────────────────────────────────────────────────┐
│                      vibe-engine                            │
│  ┌───────────────────────────────────────────────────────┐  │
│  │  Game Builder                                         │  │
│  │  - High-level scene-driven API                        │  │
│  │  - Configures RenderSettings                          │  │
│  └──────────────────────┬────────────────────────────────┘  │
│                         │                                    │
│  ┌──────────────────────▼────────────────────────────────┐  │
│  │  render/ (replaces auto_render)                       │  │
│  │  - RenderWorld: extracted render state                │  │
│  │  - Extraction: game world → render world              │  │
│  │  - Default graph configuration                        │  │
│  └──────────────────────┬────────────────────────────────┘  │
└─────────────────────────┼────────────────────────────────────┘
                          │
┌─────────────────────────▼────────────────────────────────────┐
│                     vibe-renderer                            │
│                                                              │
│  ┌────────────────────────────────────────────────────────┐ │
│  │  graph/                                                │ │
│  │  - RenderGraph: DAG of nodes                          │ │
│  │  - Node trait: unit of GPU work                       │ │
│  │  - RenderContext: passed to nodes                     │ │
│  │  - GraphResources: texture/buffer handles             │ │
│  └────────────────────────────────────────────────────────┘ │
│                                                              │
│  ┌────────────────────────────────────────────────────────┐ │
│  │  pass/                                                 │ │
│  │  - ShadowPass (single + CSM)                          │ │
│  │  - SkyboxPass                                         │ │
│  │  - OpaquePass (PBR forward)                           │ │
│  │  - TransparentPass                                    │ │
│  │  - PostProcessPass (bloom, tonemap, TAA, etc.)        │ │
│  └────────────────────────────────────────────────────────┘ │
│                                                              │
│  ┌────────────────────────────────────────────────────────┐ │
│  │  Existing modules (unchanged)                         │ │
│  │  - pbr/ (pipelines, shaders)                          │ │
│  │  - shadow.rs (ShadowMap, ShadowPipeline)              │ │
│  │  - csm/ (CascadeSplits, CsmUniform)                   │ │
│  │  - post_process/ (bloom, tonemap, etc.)               │ │
│  │  - skybox.rs                                          │ │
│  └────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────┘
```

### 3.2 Directory Structure

```
crates/vibe-renderer/src/
├── lib.rs                    # Add: pub mod graph; pub mod pass;
│
├── graph/                    # NEW: Core render graph
│   ├── mod.rs               # RenderGraph, public API
│   ├── node.rs              # Node trait definition
│   ├── context.rs           # RenderContext for node execution
│   ├── resources.rs         # GraphHandle, GraphResources
│   └── builder.rs           # GraphBuilder for construction
│
├── pass/                     # NEW: Built-in pass implementations
│   ├── mod.rs               # Re-exports
│   ├── shadow_pass.rs       # ShadowPass (single + CSM unified)
│   ├── skybox_pass.rs       # SkyboxPass
│   ├── opaque_pass.rs       # OpaquePass
│   ├── transparent_pass.rs  # TransparentPass
│   └── post_process/
│       ├── mod.rs
│       ├── bloom_pass.rs
│       ├── tonemap_pass.rs
│       ├── taa_pass.rs
│       ├── fxaa_pass.rs
│       └── ssao_pass.rs
│
├── view/                     # NEW: View abstraction
│   ├── mod.rs
│   ├── camera_view.rs       # Main camera view
│   └── shadow_view.rs       # Shadow map views (directional, point, spot)
│
└── ... (existing modules unchanged)

crates/vibe-engine/src/
├── render/                   # NEW: Replaces auto_render
│   ├── mod.rs               # setup_rendering(), public API
│   ├── world.rs             # RenderWorld resource
│   ├── extraction.rs        # Extract systems
│   ├── prepare.rs           # Prepare GPU resources
│   └── default_graph.rs     # create_default_graph()
│
└── auto_render/             # DEPRECATED: Remove after migration
```

---

## 4. Core Abstractions

### 4.1 Node Trait

The fundamental building block - a unit of GPU work.

```rust
/// A node in the render graph representing a unit of GPU work.
///
/// Nodes are self-contained and declare their resource dependencies.
/// The graph uses these declarations to determine execution order
/// and insert appropriate barriers.
pub trait Node: Send + Sync + 'static {
    /// Human-readable name for debugging and profiling.
    fn name(&self) -> &str;

    /// Declare resource inputs and outputs.
    /// Called during graph compilation to build dependency edges.
    fn describe(&self, builder: &mut NodeBuilder);

    /// Execute the node's GPU work.
    ///
    /// # Arguments
    /// * `ctx` - Render context with access to device, queue, encoders
    /// * `world` - Read-only access to the render world
    /// * `resources` - Access to graph-managed resources
    fn run(
        &self,
        ctx: &mut RenderContext,
        world: &RenderWorld,
        resources: &GraphResources,
    ) -> Result<(), NodeError>;

    /// Optional: Update internal state when settings change.
    fn on_settings_changed(&mut self, _settings: &RenderSettings) {}

    /// Optional: Handle window resize.
    fn on_resize(&mut self, _width: u32, _height: u32, _ctx: &RenderContext) {}
}
```

### 4.2 RenderGraph

The orchestrator that manages nodes and their execution.

```rust
/// The render graph - a DAG of nodes representing the render pipeline.
///
/// # Example
/// ```rust
/// let mut graph = RenderGraph::new();
///
/// // Add nodes
/// let shadows = graph.add_node("shadows", ShadowPass::new());
/// let opaque = graph.add_node("opaque", OpaquePass::new());
/// let post = graph.add_node("post_process", PostProcessPass::new());
///
/// // Declare dependencies
/// graph.add_dependency(shadows, opaque);  // shadows before opaque
/// graph.add_dependency(opaque, post);     // opaque before post-process
///
/// // Execute
/// graph.execute(&render_world, &mut encoder);
/// ```
pub struct RenderGraph {
    nodes: HashMap<NodeId, NodeSlot>,
    edges: Vec<(NodeId, NodeId)>,
    sorted_order: Vec<NodeId>,  // Topologically sorted
    resources: GraphResources,
}

impl RenderGraph {
    pub fn new() -> Self;

    /// Add a node to the graph, returning its ID.
    pub fn add_node<N: Node>(&mut self, name: &str, node: N) -> NodeId;

    /// Remove a node (and its edges) from the graph.
    pub fn remove_node(&mut self, id: NodeId) -> Option<Box<dyn Node>>;

    /// Add a dependency edge: `from` must execute before `to`.
    pub fn add_dependency(&mut self, from: NodeId, to: NodeId);

    /// Get a node by ID for configuration.
    pub fn get_node_mut<N: Node>(&mut self, id: NodeId) -> Option<&mut N>;

    /// Compile the graph (topological sort, validate).
    /// Called automatically on first execute or after modifications.
    pub fn compile(&mut self) -> Result<(), GraphError>;

    /// Execute all nodes in dependency order.
    pub fn execute(
        &mut self,
        world: &RenderWorld,
        encoder: &mut wgpu::CommandEncoder,
        surface_view: &wgpu::TextureView,
    ) -> Result<(), GraphError>;

    /// Notify all nodes of settings change.
    pub fn on_settings_changed(&mut self, settings: &RenderSettings);

    /// Notify all nodes of resize.
    pub fn on_resize(&mut self, width: u32, height: u32, ctx: &RenderContext);
}
```

### 4.3 RenderContext

Provides GPU access to nodes during execution.

```rust
/// Context passed to nodes during execution.
///
/// Provides access to the GPU device, queue, and current frame state.
pub struct RenderContext<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub encoder: &'a mut wgpu::CommandEncoder,
    pub surface_format: wgpu::TextureFormat,
    pub surface_view: &'a wgpu::TextureView,
    pub depth_view: &'a wgpu::TextureView,
    pub frame_index: u64,
    pub delta_time: f32,
}
```

### 4.4 RenderWorld

Extracted render state, separate from game world.

```rust
/// Render-specific world state, extracted from the game world each frame.
///
/// This separation enables:
/// - Clear data flow (extract → prepare → render)
/// - Potential pipelined rendering (render frame N while simulating N+1)
/// - Render-specific data structures optimized for GPU upload
pub struct RenderWorld {
    // Camera
    pub camera: ExtractedCamera,

    // Lighting
    pub directional_lights: Vec<ExtractedDirectionalLight>,
    pub point_lights: Vec<ExtractedPointLight>,
    pub spot_lights: Vec<ExtractedSpotLight>,
    pub ambient_light: ExtractedAmbientLight,

    // Renderables (sorted by phase)
    pub opaque_phase: Vec<ExtractedRenderable>,
    pub transparent_phase: Vec<ExtractedRenderable>,

    // Environment
    pub skybox: Option<ExtractedSkybox>,
    pub ibl: Option<ExtractedIbl>,

    // Settings
    pub settings: RenderSettings,
}
```

### 4.5 GraphResources

Manages textures and buffers owned by the graph.

```rust
/// Handle to a graph-managed resource.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ResourceHandle(u32);

/// Graph-managed resources with automatic lifetime tracking.
pub struct GraphResources {
    textures: HashMap<ResourceHandle, GraphTexture>,
    buffers: HashMap<ResourceHandle, GraphBuffer>,
    next_handle: u32,
}

impl GraphResources {
    /// Create a transient texture (lifetime = this frame).
    pub fn create_texture(&mut self, desc: &TextureDescriptor) -> ResourceHandle;

    /// Import an external texture (lifetime managed externally).
    pub fn import_texture(&mut self, texture: &wgpu::TextureView) -> ResourceHandle;

    /// Get a texture view by handle.
    pub fn get_texture(&self, handle: ResourceHandle) -> Option<&wgpu::TextureView>;

    /// Create a transient buffer.
    pub fn create_buffer(&mut self, desc: &BufferDescriptor) -> ResourceHandle;

    /// Get a buffer by handle.
    pub fn get_buffer(&self, handle: ResourceHandle) -> Option<&wgpu::Buffer>;
}
```

---

## 5. Pass Inventory

### 5.1 Shadow Pass

Unified shadow rendering supporting both single shadow maps and CSM.

```rust
/// Shadow pass supporting single shadow maps and Cascaded Shadow Maps (CSM).
///
/// # Configuration
/// - `ShadowSettings::single()` - Single 2K shadow map
/// - `ShadowSettings::csm(CsmConfig::high())` - 4-cascade CSM
///
/// # Outputs
/// - `shadow_atlas`: Depth texture containing shadow data
/// - `shadow_uniform`: Buffer with shadow matrices and settings
pub struct ShadowPass {
    shadow_pipeline: ShadowPipeline,
    csm_config: CsmConfig,

    // Resources (created on first run / resize)
    shadow_atlas: Option<wgpu::Texture>,
    shadow_atlas_view: Option<wgpu::TextureView>,
    cascade_views: Vec<wgpu::TextureView>,  // For CSM: 4 views into atlas
    uniform_buffer: Option<wgpu::Buffer>,
}

impl ShadowPass {
    pub fn new(settings: &ShadowSettings) -> Self;

    /// Get the shadow atlas view for binding in other passes.
    pub fn shadow_atlas_view(&self) -> Option<&wgpu::TextureView>;

    /// Get the shadow uniform buffer for binding.
    pub fn shadow_uniform_buffer(&self) -> Option<&wgpu::Buffer>;
}

impl Node for ShadowPass {
    fn name(&self) -> &str { "shadows" }

    fn describe(&self, builder: &mut NodeBuilder) {
        builder.writes_texture("shadow_atlas");
        builder.writes_buffer("shadow_uniform");
    }

    fn run(&self, ctx: &mut RenderContext, world: &RenderWorld, _res: &GraphResources) -> Result<(), NodeError> {
        let Some(dir_light) = world.directional_lights.first() else {
            return Ok(()); // No shadow-casting light
        };

        if self.csm_config.cascade_count > 0 {
            self.render_csm(ctx, world, dir_light)?;
        } else {
            self.render_single(ctx, world, dir_light)?;
        }

        Ok(())
    }
}
```

### 5.2 Opaque Pass

Main scene rendering for opaque geometry.

```rust
/// Opaque geometry pass using PBR forward rendering.
///
/// # Inputs
/// - `shadow_atlas`: Shadow depth texture from ShadowPass
/// - `shadow_uniform`: Shadow matrices from ShadowPass
///
/// # Outputs
/// - Renders to HDR color target
/// - Writes to depth buffer
pub struct OpaquePass {
    pbr_pipeline: PbrPipeline,

    // Bind groups
    camera_bind_group: Option<wgpu::BindGroup>,
    lighting_bind_group: Option<wgpu::BindGroup>,
    shadow_bind_group: Option<wgpu::BindGroup>,
}

impl Node for OpaquePass {
    fn name(&self) -> &str { "opaque" }

    fn describe(&self, builder: &mut NodeBuilder) {
        builder.reads_texture("shadow_atlas");
        builder.reads_buffer("shadow_uniform");
        builder.writes_texture("hdr_color");
        builder.writes_texture("depth");
    }

    fn run(&self, ctx: &mut RenderContext, world: &RenderWorld, res: &GraphResources) -> Result<(), NodeError> {
        // Update camera uniform
        // Update lighting uniform
        // Bind shadow resources
        // Draw opaque_phase renderables
    }
}
```

### 5.3 Post-Process Passes

Each post-process effect as a separate node for maximum configurability.

```rust
/// Bloom pass - extracts bright areas and blurs them.
pub struct BloomPass {
    settings: BloomSettings,
    threshold_pipeline: wgpu::ComputePipeline,
    blur_pipeline: wgpu::ComputePipeline,
    bloom_texture: Option<wgpu::Texture>,
}

impl Node for BloomPass {
    fn name(&self) -> &str { "bloom" }

    fn describe(&self, builder: &mut NodeBuilder) {
        builder.reads_texture("hdr_color");
        builder.writes_texture("bloom_texture");
    }
    // ...
}

/// Tonemapping pass - converts HDR to SDR with exposure control.
pub struct TonemapPass {
    settings: TonemapSettings,
    pipeline: wgpu::RenderPipeline,
}

impl Node for TonemapPass {
    fn name(&self) -> &str { "tonemap" }

    fn describe(&self, builder: &mut NodeBuilder) {
        builder.reads_texture("hdr_color");
        builder.reads_texture("bloom_texture");
        builder.writes_texture("ldr_output");
    }
    // ...
}
```

### 5.4 Complete Pass List

| Pass | Description | Inputs | Outputs |
|------|-------------|--------|---------|
| `ShadowPass` | Single + CSM shadows | scene geometry | `shadow_atlas`, `shadow_uniform` |
| `DepthPrepass` | Early depth + HiZ | scene geometry | `depth`, `hiz_pyramid` |
| `SkyboxPass` | Procedural/cubemap sky | camera | `hdr_color` |
| `OpaquePass` | PBR forward opaque | shadows, depth | `hdr_color`, `depth`, `normals` |
| `TransparentPass` | Sorted transparent | hdr_color, depth | `hdr_color` |
| `SsaoPass` | Screen-space AO | depth, normals | `ao_texture` |
| `SsrPass` | Screen-space reflections | hdr_color, depth, hiz | `ssr_texture` |
| `BloomPass` | Bloom extraction + blur | hdr_color | `bloom_texture` |
| `TaaPass` | Temporal AA | hdr_color, depth, motion | `hdr_color` (resolved) |
| `TonemapPass` | HDR → SDR | hdr_color, bloom | `ldr_output` |
| `FxaaPass` | Optional FXAA | ldr_output | `final_output` |
| `DebugOverlayPass` | Debug text/shapes | final | `final_output` |

---

## 6. Resource Management

### 6.1 Resource Types

| Type | Description | Example |
|------|-------------|---------|
| **Transient** | Frame-scoped, can alias memory | G-buffer, bloom mips |
| **Persistent** | Lives across frames | TAA history, mesh cache |
| **External** | Managed outside graph | Swapchain, imported textures |

### 6.2 Well-Known Resources

Standard resource names used across passes:

```rust
pub mod resources {
    // Outputs from ShadowPass
    pub const SHADOW_ATLAS: &str = "shadow_atlas";
    pub const SHADOW_UNIFORM: &str = "shadow_uniform";
    pub const CSM_UNIFORM: &str = "csm_uniform";

    // Outputs from DepthPrepass
    pub const DEPTH: &str = "depth";
    pub const HIZ_PYRAMID: &str = "hiz_pyramid";

    // Main color targets
    pub const HDR_COLOR: &str = "hdr_color";
    pub const LDR_OUTPUT: &str = "ldr_output";

    // G-buffer (if deferred)
    pub const GBUFFER_ALBEDO: &str = "gbuffer_albedo";
    pub const GBUFFER_NORMAL: &str = "gbuffer_normal";
    pub const GBUFFER_MATERIAL: &str = "gbuffer_material";

    // Post-process intermediates
    pub const BLOOM_TEXTURE: &str = "bloom_texture";
    pub const AO_TEXTURE: &str = "ao_texture";
    pub const SSR_TEXTURE: &str = "ssr_texture";
    pub const TAA_HISTORY: &str = "taa_history";
    pub const MOTION_VECTORS: &str = "motion_vectors";
}
```

### 6.3 Memory Aliasing (Future)

For memory efficiency, transient resources with non-overlapping lifetimes can share GPU memory:

```
Frame Timeline:
├── ShadowPass ─────────────┐
│   [shadow_atlas]          │
├── OpaquePass ─────────────┼──────────────────────────┐
│                           │   [hdr_color] [depth]    │
├── BloomPass ──────────────┼──────────────────────────┼─────────┐
│                           │                          │ [bloom] │
├── TonemapPass ────────────┼──────────────────────────┼─────────┤
│                           │                          │         │
└───────────────────────────┴──────────────────────────┴─────────┘

Memory Aliasing Opportunity:
- shadow_atlas memory can be reused by bloom_texture (non-overlapping)
- Requires tracking resource lifetimes
```

---

## 7. Configuration & Extensibility

### 7.1 Default Graph Creation

```rust
/// Create the default render graph for PBR forward rendering.
pub fn create_default_graph(settings: &RenderSettings) -> RenderGraph {
    let mut graph = RenderGraph::new();

    // === Shadow Pass ===
    let shadows = graph.add_node("shadows", ShadowPass::new(&settings.shadows));

    // === Depth Prepass (optional) ===
    let depth_prepass = if settings.depth_prepass.enabled {
        Some(graph.add_node("depth_prepass", DepthPrepass::new()))
    } else {
        None
    };

    // === Skybox ===
    let skybox = graph.add_node("skybox", SkyboxPass::new());

    // === Opaque Pass ===
    let opaque = graph.add_node("opaque", OpaquePass::new());
    graph.add_dependency(shadows, opaque);
    if let Some(dp) = depth_prepass {
        graph.add_dependency(dp, opaque);
    }

    // === Transparent Pass ===
    let transparent = graph.add_node("transparent", TransparentPass::new());
    graph.add_dependency(opaque, transparent);

    // === Post-Processing Chain ===
    let mut last_pass = transparent;

    // SSAO
    if settings.effects.ssao.enabled {
        let ssao = graph.add_node("ssao", SsaoPass::new(&settings.effects.ssao));
        graph.add_dependency(opaque, ssao);
        // SSAO applied during lighting, not a dependency chain
    }

    // SSR
    if settings.effects.ssr.enabled {
        let ssr = graph.add_node("ssr", SsrPass::new(&settings.effects.ssr));
        graph.add_dependency(last_pass, ssr);
        last_pass = ssr;
    }

    // Bloom
    if settings.effects.bloom.enabled {
        let bloom = graph.add_node("bloom", BloomPass::new(&settings.effects.bloom));
        graph.add_dependency(last_pass, bloom);
        last_pass = bloom;
    }

    // TAA
    if matches!(settings.anti_aliasing, AntiAliasingMode::Taa) {
        let taa = graph.add_node("taa", TaaPass::new());
        graph.add_dependency(last_pass, taa);
        last_pass = taa;
    }

    // Tonemapping (always)
    let tonemap = graph.add_node("tonemap", TonemapPass::new(&settings.tonemapping));
    graph.add_dependency(last_pass, tonemap);
    last_pass = tonemap;

    // FXAA (if enabled and not using TAA)
    if matches!(settings.anti_aliasing, AntiAliasingMode::Fxaa) {
        let fxaa = graph.add_node("fxaa", FxaaPass::new());
        graph.add_dependency(last_pass, fxaa);
        last_pass = fxaa;
    }

    // Debug overlay
    if settings.debug.overlay_enabled {
        let overlay = graph.add_node("debug_overlay", DebugOverlayPass::new());
        graph.add_dependency(last_pass, overlay);
    }

    graph.compile().expect("Default graph should be valid");
    graph
}
```

### 7.2 User Customization

```rust
// Example: User adds custom pass
let mut graph = create_default_graph(&settings);

// Add custom outline pass after opaque
let outline = graph.add_node("outline", MyOutlinePass::new());
let opaque_id = graph.find_node("opaque").unwrap();
let transparent_id = graph.find_node("transparent").unwrap();
graph.add_dependency(opaque_id, outline);
graph.add_dependency(outline, transparent_id);

// Remove bloom if not needed
if let Some(bloom_id) = graph.find_node("bloom") {
    graph.remove_node(bloom_id);
}

// Modify existing pass
if let Some(shadow_pass) = graph.get_node_mut::<ShadowPass>("shadows") {
    shadow_pass.set_csm_config(CsmConfig::ultra());
}
```

### 7.3 RenderSettings Integration

```rust
/// Complete render settings - user-facing configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RenderSettings {
    pub quality: QualityPreset,

    // Shadows
    pub shadows: ShadowSettings,

    // Anti-aliasing
    pub anti_aliasing: AntiAliasingMode,

    // Post-processing
    pub effects: EffectSettings,

    // Tonemapping
    pub tonemapping: TonemapSettings,

    // Debug
    pub debug: DebugSettings,

    // Advanced
    pub depth_prepass: DepthPrepassSettings,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShadowSettings {
    pub enabled: bool,
    pub mode: ShadowMode,  // Single, Csm
    pub csm: CsmConfig,
    pub bias: f32,
    pub normal_bias: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ShadowMode {
    /// Single shadow map (legacy, simple)
    Single { resolution: u32 },
    /// Cascaded Shadow Maps
    Csm,
}
```

---

## 8. Migration Strategy

### 8.1 Phase Overview

| Phase | Work | Duration | Risk |
|-------|------|----------|------|
| **Phase 1** | Core graph abstractions | 1 week | Low |
| **Phase 2** | ShadowPass (fix CSM) | 1 week | Medium |
| **Phase 3** | Remaining passes | 2 weeks | Low |
| **Phase 4** | Replace auto_render | 1 week | Medium |
| **Phase 5** | Advanced features | Ongoing | Low |

### 8.2 Phase 1: Core Graph Abstractions

**Goal:** Implement `RenderGraph`, `Node` trait, `RenderContext` in vibe-renderer.

**Files to create:**
```
crates/vibe-renderer/src/graph/
├── mod.rs           # ~50 lines
├── node.rs          # ~100 lines
├── context.rs       # ~80 lines
├── resources.rs     # ~150 lines
└── builder.rs       # ~100 lines
```

**Validation:**
- Unit tests for graph compilation (topological sort)
- Unit tests for dependency cycle detection
- Integration test: empty graph executes without error

### 8.3 Phase 2: ShadowPass Implementation

**Goal:** Unified shadow pass supporting single + CSM. **This fixes the CSM demo.**

**Files to create:**
```
crates/vibe-renderer/src/pass/
├── mod.rs           # ~30 lines
└── shadow_pass.rs   # ~400 lines
```

**Validation:**
- CSM demo shows shadows
- Shadow quality matches existing single shadow maps
- All 4 cascades render correctly

### 8.4 Phase 3: Remaining Passes

**Goal:** Migrate all rendering to pass-based architecture.

**Order:**
1. `SkyboxPass` - Simple, standalone
2. `OpaquePass` - Core PBR rendering
3. `TransparentPass` - Sorted alpha blending
4. `BloomPass` - First post-process
5. `TonemapPass` - Final output
6. `TaaPass` - Temporal accumulation
7. `SsaoPass`, `SsrPass` - Screen-space effects

### 8.5 Phase 4: Replace auto_render

**Goal:** Switch vibe-engine to use new render system.

**Steps:**
1. Create `crates/vibe-engine/src/render/` module
2. Implement `RenderWorld` extraction from ECS
3. Implement `setup_rendering()` using `create_default_graph()`
4. Update `Game` builder to use new system
5. Remove `auto_render/` directory
6. Update all examples

### 8.6 Phase 5: Advanced Features

**Future work enabled by this architecture:**
- Async compute scheduling
- Resource memory aliasing
- Deferred rendering path
- GPU-driven rendering integration
- Custom user passes
- Render graph visualization/debugging

---

## 9. Future Considerations

### 9.1 Deferred Rendering Path

The graph architecture supports adding a deferred path:

```rust
pub fn create_deferred_graph(settings: &RenderSettings) -> RenderGraph {
    let mut graph = RenderGraph::new();

    // G-buffer pass (replaces opaque)
    let gbuffer = graph.add_node("gbuffer", GBufferPass::new());

    // Deferred lighting
    let lighting = graph.add_node("deferred_lighting", DeferredLightingPass::new());
    graph.add_dependency(gbuffer, lighting);

    // ... rest of pipeline
}
```

### 9.2 GPU-Driven Rendering

The pass architecture can integrate GPU-driven rendering:

```rust
impl Node for OpaquePass {
    fn run(&self, ctx: &mut RenderContext, world: &RenderWorld, _res: &GraphResources) {
        if world.settings.gpu_driven.enabled {
            // GPU culling + indirect draw
            self.gpu_driven_render(ctx, world);
        } else {
            // CPU-driven draw calls
            self.cpu_driven_render(ctx, world);
        }
    }
}
```

### 9.3 Multi-View Rendering (VR)

```rust
// VR: Two views with shared shadow pass
let shadows = graph.add_node("shadows", ShadowPass::new());
let left_eye = graph.add_node("left_eye", OpaquePass::new_for_view(View::LeftEye));
let right_eye = graph.add_node("right_eye", OpaquePass::new_for_view(View::RightEye));

graph.add_dependency(shadows, left_eye);
graph.add_dependency(shadows, right_eye);
// left_eye and right_eye can execute in parallel
```

### 9.4 Render Graph Visualization

```
┌─────────────────────────────────────────────────────────┐
│                    Render Graph                         │
├─────────────────────────────────────────────────────────┤
│                                                         │
│  [shadows] ─────┬──────────────────────────────────┐    │
│                 │                                  │    │
│  [depth_prepass]┼──► [opaque] ──► [transparent] ──┼──┐ │
│                 │         │                       │  │ │
│  [skybox] ──────┘         │                       │  │ │
│                           ▼                       │  │ │
│                       [ssao]                      │  │ │
│                                                   │  │ │
│                       [ssr] ◄─────────────────────┘  │ │
│                         │                            │ │
│                         ▼                            │ │
│                      [bloom]                         │ │
│                         │                            │ │
│                         ▼                            │ │
│                       [taa]                          │ │
│                         │                            │ │
│                         ▼                            │ │
│                     [tonemap]                        │ │
│                         │                            │ │
│                         ▼                            │ │
│                      [output]                        │ │
│                                                      │ │
└──────────────────────────────────────────────────────┘ │
```

---

## 10. References

### 10.1 Primary Sources

| Source | Description |
|--------|-------------|
| [Frostbite Frame Graph (GDC 2017)](https://www.gdcvault.com/play/1024612/FrameGraph-Extensible-Rendering-Architecture-in) | Original frame graph presentation |
| [Render Graphs - Riccardo Loggini](https://logins.github.io/graphics/2021/05/31/RenderGraphs.html) | Comprehensive render graph overview |
| [Bevy Render Architecture](https://bevy-cheatbook.github.io/gpu/intro.html) | Bevy's Rust/wgpu implementation |
| [Unity Render Graph](https://docs.unity3d.com/Packages/com.unity.render-pipelines.core@14.0/manual/render-graph-system.html) | Unity's SRP render graph |
| [Unreal RDG](https://docs.unrealengine.com/5.0/en-US/render-dependency-graph-in-unreal-engine/) | Unreal's Render Dependency Graph |

### 10.2 Additional Reading

| Source | Description |
|--------|-------------|
| [Forward+ Rendering](https://www.3dgep.com/forward-plus/) | Tiled forward rendering explanation |
| [Destiny Renderer GDC 2015](https://advances.realtimerendering.com/destiny/gdc_2015/) | Destiny's architecture (inspired Bevy) |
| [Godot Compositor](https://docs.godotengine.org/en/stable/tutorials/rendering/compositor.html) | Godot's approach |
| [SIGGRAPH Advances in Real-Time Rendering](https://advances.realtimerendering.com/) | Annual production techniques |

### 10.3 Internal References

| Document | Description |
|----------|-------------|
| [state-of-the-art-renderer.md](state-of-the-art-renderer.md) | AAA renderer checklist |
| [renderer-gap-analysis.md](renderer-gap-analysis.md) | Current vs target analysis |
| [render-capability-spec.md](render-capability-spec.md) | Renderer capabilities spec |

---

## Appendix A: Naming Conventions

### A.1 Module Names

| Current | Proposed | Rationale |
|---------|----------|-----------|
| `auto_render` | `render` | Clearer, matches `vibe-renderer` |
| `auto_render/state.rs` | `render/world.rs` | Industry term: "Render World" |
| `auto_render/render_loop.rs` | `graph/` module | It's a render graph |

### A.2 Type Names

| Current | Proposed | Rationale |
|---------|----------|-----------|
| `AutoRenderState` | `RenderWorld` | Bevy/industry term |
| (none) | `RenderGraph` | Industry standard |
| (none) | `Node` | Industry standard |
| (none) | `Pass` / `*Pass` | Industry standard suffix |

### A.3 Pass Naming Convention

All passes use the `*Pass` suffix:
- `ShadowPass`
- `OpaquePass`
- `TransparentPass`
- `BloomPass`
- `TonemapPass`

---

## Appendix B: Comparison with Current Implementation

### B.1 Lines of Code Estimate

| Component | Current | Proposed | Notes |
|-----------|---------|----------|-------|
| Core orchestration | ~700 (render_loop.rs) | ~300 (graph/) | Simpler with graph |
| State management | ~600 (state.rs + gpu_init.rs) | ~400 (world.rs + passes) | Distributed to passes |
| Shadow rendering | ~300 (scattered) | ~400 (shadow_pass.rs) | Consolidated, CSM works |
| Post-processing | ~500 (inline) | ~600 (pass/*.rs) | More modular |
| **Total** | ~2100 | ~1700 | Cleaner, more features |

### B.2 Complexity Reduction

| Metric | Current | Proposed |
|--------|---------|----------|
| God objects | 1 (AutoRenderState) | 0 |
| Max file length | 700 lines | <400 lines |
| Pass coupling | High (shared state) | Low (explicit deps) |
| Configuration | Limited | Full graph control |
| Testing | Hard (monolithic) | Easy (per-pass) |

---

*Document version: 1.0*
*Last updated: January 2026*
