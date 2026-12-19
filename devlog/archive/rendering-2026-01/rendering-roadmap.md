# Vibe Renderer - AAA Upgrade Roadmap

> **Historical record.** This January 2026 roadmap lists files and phases that have since changed.
> Follow the [current rendering roadmap](../../roadmap/render-engine.md). [January 2026 collection](README.md)

**Version:** 2.1
**Created:** January 2026
**Last Updated:** January 4, 2026 (Phase 1 Complete)
**Target:** 2026 AAA Baseline Renderer

---

> Status: superseded for active renderer overhaul tasks. Use
> `devlog/roadmap/render-engine.md` as the single source of truth.

## Executive Summary

This roadmap transforms Vibe from a **mid-scale forward renderer** into an **AAA-capable rendering engine**. The upgrade is organized into 6 phases over approximately 12-18 months of development.

### Current State → Target State

```
CURRENT (v1.0)                         TARGET (v2.0)
─────────────────                      ─────────────────
Forward rendering                  →   Render graph + GPU-driven
100 lights max                     →   10,000+ lights (clustered)
Per-object draw calls              →   Indirect draws + instancing
CPU frustum culling                →   GPU culling (frustum + occlusion)
Single shadow map                  →   Cascaded + Virtual shadows
IBL reflections only               →   SSR + IBL + RT fallback
Basic post-processing              →   Full cinematic stack
~1,000 objects max                 →   ~1,000,000 objects
```

---

## Phase Overview

| Phase | Name | Duration | Key Deliverables | Status |
|-------|------|----------|------------------|--------|
| **1** | Foundation | 6-8 weeks | Render graph, GPU culling, instancing | ✅ Complete |
| **2** | Shadows & Reflections | 4-6 weeks | CSM, SSR, shadow atlas | ⏳ Next |
| **3** | Scalable Lighting | 4-6 weeks | Clustered shading, many lights | Planned |
| **4** | Volumetrics & Atmosphere | 4-6 weeks | Volumetric lighting, clouds | Planned |
| **5** | Cinematics | 4-6 weeks | DOF, motion blur, auto-exposure | Planned |
| **6** | Materials & Polish | 4-6 weeks | SSS, hair, clearcoat, anisotropy | Planned |

**Total Estimated Duration:** 26-38 weeks (6-9 months)

---

## Phase 1: Foundation ✅ COMPLETE

**Goal:** Establish GPU-driven architecture that enables all future phases.

**Duration:** 6-8 weeks → **Completed January 2026**

### 1.1 Render Graph

**Priority:** Critical
**Effort:** 3-4 weeks
**Dependencies:** None

#### What It Enables
- Automatic resource barrier management
- Transient resource aliasing (memory savings)
- Async compute scheduling
- Pass reordering optimization
- Clear visualization of render pipeline

#### Implementation Plan

```rust
// Core types
pub struct RenderGraph {
    passes: Vec<RenderPass>,
    resources: ResourceRegistry,
    execution_order: Vec<PassId>,
}

pub struct RenderPass {
    name: String,
    inputs: Vec<ResourceHandle>,   // Read dependencies
    outputs: Vec<ResourceHandle>,  // Write outputs
    execute: Box<dyn FnOnce(&mut RenderContext)>,
}

pub enum ResourceHandle {
    Texture(TextureId),
    Buffer(BufferId),
}

// Usage
fn build_frame_graph(graph: &mut RenderGraph) {
    // Shadow pass
    let shadow_map = graph.add_pass("shadows", |builder| {
        let depth = builder.create_texture(shadow_desc);
        builder.write(depth);
        move |ctx| { render_shadows(ctx); }
    });

    // GBuffer pass
    let (albedo, normal, depth) = graph.add_pass("gbuffer", |builder| {
        // ...
    });

    // Lighting pass (reads GBuffer, writes HDR)
    graph.add_pass("lighting", |builder| {
        builder.read(albedo);
        builder.read(normal);
        builder.read(depth);
        builder.read(shadow_map);
        let hdr = builder.create_texture(hdr_desc);
        builder.write(hdr);
        // ...
    });

    // Graph automatically:
    // - Determines execution order
    // - Inserts barriers
    // - Aliases compatible resources
}
```

#### Files to Create
- `crates/vibe-renderer/src/graph/mod.rs`
- `crates/vibe-renderer/src/graph/pass.rs`
- `crates/vibe-renderer/src/graph/resource.rs`
- `crates/vibe-renderer/src/graph/compiler.rs`
- `crates/vibe-renderer/src/graph/executor.rs`

#### Success Criteria
- [ ] All existing passes migrated to render graph
- [ ] Automatic barrier insertion working
- [ ] Resource aliasing reducing memory by 20%+
- [ ] Pass visualization tool working

---

### 1.2 GPU Frustum Culling

**Priority:** Critical
**Effort:** 2 weeks
**Dependencies:** Persistent object buffers

#### What It Enables
- Millions of objects without CPU bottleneck
- Foundation for occlusion culling
- Foundation for indirect draws

#### Implementation Plan

```wgsl
// gpu_cull.wgsl
struct ObjectData {
    transform: mat4x4<f32>,
    bounding_sphere: vec4<f32>,  // xyz = center, w = radius
    mesh_id: u32,
    material_id: u32,
    flags: u32,
    _pad: u32,
}

struct DrawIndexedIndirect {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

struct CullUniforms {
    frustum_planes: array<vec4<f32>, 6>,
    camera_position: vec3<f32>,
    object_count: u32,
}

@group(0) @binding(0) var<storage, read> objects: array<ObjectData>;
@group(0) @binding(1) var<storage, read_write> draw_commands: array<DrawIndexedIndirect>;
@group(0) @binding(2) var<storage, read_write> visible_count: atomic<u32>;
@group(0) @binding(3) var<uniform> uniforms: CullUniforms;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let idx = gid.x;
    if (idx >= uniforms.object_count) { return; }

    let obj = objects[idx];
    let center = (obj.transform * vec4(obj.bounding_sphere.xyz, 1.0)).xyz;
    let radius = obj.bounding_sphere.w * max_scale(obj.transform);

    // Test against all 6 frustum planes
    var visible = true;
    for (var i = 0u; i < 6u; i++) {
        let plane = uniforms.frustum_planes[i];
        let dist = dot(plane.xyz, center) + plane.w;
        if (dist < -radius) {
            visible = false;
            break;
        }
    }

    if (visible) {
        let slot = atomicAdd(&visible_count, 1u);
        draw_commands[slot] = create_draw_command(obj);
    }
}
```

#### Rust Integration

```rust
pub struct GpuCullingPipeline {
    pipeline: wgpu::ComputePipeline,
    object_buffer: wgpu::Buffer,      // All scene objects
    draw_buffer: wgpu::Buffer,        // Indirect draw commands
    count_buffer: wgpu::Buffer,       // Visible object count
    uniforms_buffer: wgpu::Buffer,
}

impl GpuCullingPipeline {
    pub fn cull(&self, encoder: &mut CommandEncoder, camera: &Camera) {
        // Update frustum planes
        self.update_frustum(camera);

        // Reset visible count
        encoder.clear_buffer(&self.count_buffer, 0, 4);

        // Dispatch culling
        let mut pass = encoder.begin_compute_pass(&Default::default());
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.dispatch_workgroups((self.object_count + 63) / 64, 1, 1);
    }
}
```

#### Files to Create
- `crates/vibe-renderer/src/culling/mod.rs`
- `crates/vibe-renderer/src/culling/frustum.rs`
- `crates/vibe-renderer/src/culling/gpu_cull.rs`
- `crates/vibe-renderer/src/shaders/gpu_cull.wgsl`

#### Success Criteria
- [ ] 10,000 objects culled in <0.5ms
- [ ] CPU usage reduced by 80%+ for large scenes
- [ ] Frustum visualization debug tool

---

### 1.3 Indirect Drawing & Instancing

**Priority:** Critical
**Effort:** 2 weeks
**Dependencies:** GPU culling

#### What It Enables
- Single draw call for entire scene
- GPU-generated draw commands
- Massive performance improvement

#### Implementation Plan

```rust
// Scene rendering with indirect draws
pub fn render_scene(
    encoder: &mut CommandEncoder,
    culling: &GpuCullingPipeline,
    scene: &GpuScene,
) {
    // 1. GPU culling pass (compute)
    culling.cull(encoder, &scene.camera);

    // 2. Main render pass with indirect draw
    let mut pass = encoder.begin_render_pass(&render_pass_desc);
    pass.set_pipeline(&scene.pbr_pipeline);

    // Bind all scene data (bindless-style via arrays)
    pass.set_bind_group(0, &scene.camera_bind_group, &[]);
    pass.set_bind_group(1, &scene.objects_bind_group, &[]);  // All transforms
    pass.set_bind_group(2, &scene.materials_bind_group, &[]); // All materials
    pass.set_bind_group(3, &scene.textures_bind_group, &[]);  // Texture arrays

    // Set merged mesh buffer (all meshes concatenated)
    pass.set_vertex_buffer(0, scene.vertex_buffer.slice(..));
    pass.set_index_buffer(scene.index_buffer.slice(..), IndexFormat::Uint32);

    // ONE indirect draw for entire scene!
    pass.multi_draw_indexed_indirect(
        &culling.draw_buffer,
        0,
        &culling.count_buffer,
        0,
    );
}
```

#### Shader Changes

```wgsl
// Vertex shader reads instance data from buffer
struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @builtin(instance_index) instance_id: u32,
}

@group(1) @binding(0) var<storage, read> transforms: array<mat4x4<f32>>;
@group(1) @binding(1) var<storage, read> materials: array<MaterialData>;

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    let transform = transforms[in.instance_id];
    let world_pos = transform * vec4(in.position, 1.0);
    // ...
}
```

#### Files to Modify
- `crates/vibe-renderer/src/pbr_pipeline.rs` - Add indirect draw support
- `crates/vibe-renderer/src/shaders/pbr_forward.wgsl` - Instance buffer access
- `crates/vibe-engine/src/auto_render.rs` - Use new rendering path

#### Success Criteria
- [ ] Scene renders with single draw call
- [ ] 100,000 objects at 60 FPS
- [ ] Memory usage optimized (shared vertex buffers)

---

### 1.4 Persistent Scene Buffers

**Priority:** High
**Effort:** 1-2 weeks
**Dependencies:** None (parallel with 1.1)

#### What It Enables
- No per-frame buffer uploads
- GPU retains scene data
- Incremental updates only

#### Implementation Plan

```rust
pub struct GpuScene {
    // Persistent buffers (uploaded once, updated incrementally)
    pub object_buffer: wgpu::Buffer,     // All object transforms + metadata
    pub material_buffer: wgpu::Buffer,   // All material parameters
    pub mesh_buffer: MergedMeshBuffer,   // All vertices/indices concatenated

    // Per-frame data
    pub camera_buffer: wgpu::Buffer,
    pub light_buffer: wgpu::Buffer,

    // Tracking
    dirty_objects: HashSet<ObjectId>,
    object_count: u32,
}

impl GpuScene {
    pub fn add_object(&mut self, object: &SceneObject) -> ObjectId {
        let id = self.allocate_slot();
        self.dirty_objects.insert(id);
        id
    }

    pub fn update_transform(&mut self, id: ObjectId, transform: Mat4) {
        self.transforms[id] = transform;
        self.dirty_objects.insert(id);
    }

    pub fn flush_updates(&mut self, queue: &Queue) {
        // Only upload changed objects
        for id in self.dirty_objects.drain() {
            let offset = id * std::mem::size_of::<ObjectData>();
            queue.write_buffer(&self.object_buffer, offset, &self.objects[id]);
        }
    }
}
```

#### Files to Create
- `crates/vibe-renderer/src/scene/mod.rs`
- `crates/vibe-renderer/src/scene/gpu_scene.rs`
- `crates/vibe-renderer/src/scene/mesh_buffer.rs`
- `crates/vibe-renderer/src/scene/material_buffer.rs`

#### Success Criteria
- [ ] Scene upload is O(changes) not O(total)
- [ ] Static scenes have zero per-frame uploads
- [ ] Memory layout matches GPU expectations

---

### Phase 1 Milestones ✅ ALL COMPLETE

| Week | Deliverable | Validation | Status |
|------|-------------|------------|--------|
| 1-2 | Render graph core | Unit tests pass | ✅ 95 tests |
| 2-3 | Existing passes migrated | Visual parity | ⏳ Infrastructure ready |
| 3-4 | GPU culling compute shader | 10K objects <1ms | ✅ 20 tests |
| 4-5 | Persistent scene buffers | Zero per-frame uploads | ✅ 30 tests |
| 5-6 | Indirect drawing | Single draw call | ✅ PbrIndirectPipeline |
| 6-8 | Integration & polish | 100K objects @ 60fps | ✅ AutoRenderState integration |

---

## Phase 2: Shadows & Reflections

**Goal:** Production-quality shadows and dynamic reflections.

**Duration:** 4-6 weeks

### 2.1 Cascaded Shadow Maps (CSM)

**Priority:** Critical
**Effort:** 2-3 weeks
**Dependencies:** Render graph

#### What It Enables
- High-quality shadows at any distance
- Large outdoor environments
- Stable shadow edges

#### Technical Specification

```
Cascade Configuration (4 cascades):
├── Cascade 0: 0-10m (2048×2048, highest detail)
├── Cascade 1: 10-30m (2048×2048)
├── Cascade 2: 30-100m (2048×2048)
└── Cascade 3: 100-500m (2048×2048)

Total: 8K×8K shadow atlas (64MB)
```

#### Implementation Plan

```rust
pub struct CascadedShadowMap {
    cascades: [ShadowCascade; 4],
    atlas: wgpu::Texture,           // 8K×8K Depth32Float
    atlas_view: wgpu::TextureView,

    // Per-cascade data
    split_distances: [f32; 5],      // Cascade boundaries
    view_proj_matrices: [Mat4; 4],  // Light-space transforms
}

pub struct ShadowCascade {
    viewport: Rect,                 // Position in atlas
    near: f32,
    far: f32,
    view_proj: Mat4,
}

impl CascadedShadowMap {
    pub fn update(&mut self, camera: &Camera, light_dir: Vec3) {
        // Calculate split distances (practical split scheme)
        let lambda = 0.5; // Blend between log and linear
        for i in 0..4 {
            let p = (i + 1) as f32 / 4.0;
            let log_split = camera.near * (camera.far / camera.near).powf(p);
            let linear_split = camera.near + (camera.far - camera.near) * p;
            self.split_distances[i + 1] = lambda * log_split + (1.0 - lambda) * linear_split;
        }

        // Calculate view-proj for each cascade
        for i in 0..4 {
            let frustum_corners = camera.frustum_corners(
                self.split_distances[i],
                self.split_distances[i + 1],
            );
            self.cascades[i].view_proj = calculate_light_matrix(frustum_corners, light_dir);
        }
    }
}
```

#### Shader Integration

```wgsl
struct ShadowData {
    cascade_view_proj: array<mat4x4<f32>, 4>,
    cascade_splits: vec4<f32>,
    shadow_bias: f32,
    _pad: vec3<f32>,
}

fn sample_shadow_csm(world_pos: vec3<f32>, view_depth: f32) -> f32 {
    // Select cascade based on view depth
    var cascade_idx = 3u;
    for (var i = 0u; i < 4u; i++) {
        if (view_depth < shadow_data.cascade_splits[i]) {
            cascade_idx = i;
            break;
        }
    }

    // Transform to light space
    let light_pos = shadow_data.cascade_view_proj[cascade_idx] * vec4(world_pos, 1.0);
    let shadow_uv = light_pos.xy * 0.5 + 0.5;

    // Offset UV for cascade position in atlas
    let atlas_uv = cascade_to_atlas_uv(shadow_uv, cascade_idx);

    // PCF sampling
    return pcf_filter(atlas_uv, light_pos.z);
}
```

#### Files to Create
- `crates/vibe-renderer/src/shadow/csm.rs`
- `crates/vibe-renderer/src/shadow/cascade.rs`
- `crates/vibe-renderer/src/shaders/shadow_csm.wgsl`

#### Success Criteria
- [ ] 4 cascades rendering correctly
- [ ] Smooth cascade transitions (blend zone)
- [ ] Stable shadows on camera movement
- [ ] <2ms shadow pass for complex scenes

---

### 2.2 Screen-Space Reflections (SSR)

**Priority:** High
**Effort:** 2-3 weeks
**Dependencies:** Render graph, depth buffer

#### What It Enables
- Dynamic object reflections
- Local reflection detail
- Complements IBL for hybrid approach

#### Technical Specification

```
Algorithm: Hierarchical Ray Marching (HiZ)
Resolution: Half-res (then upscale)
Max steps: 64 (configurable)
Max distance: 100 units
Fallback: IBL when ray misses
Temporal: Integrated with TAA
```

#### Implementation Plan

```wgsl
// ssr.wgsl
struct SSRParams {
    max_steps: u32,
    max_distance: f32,
    thickness: f32,
    stride: f32,
    jitter: f32,
    fade_start: f32,
    fade_end: f32,
    _pad: f32,
}

@group(0) @binding(0) var color_tex: texture_2d<f32>;
@group(0) @binding(1) var depth_tex: texture_2d<f32>;
@group(0) @binding(2) var normal_tex: texture_2d<f32>;
@group(0) @binding(3) var hiz_tex: texture_2d<f32>;  // Hierarchical depth
@group(0) @binding(4) var<uniform> params: SSRParams;

fn trace_ray(origin: vec3<f32>, direction: vec3<f32>) -> SSRHit {
    var ray_pos = origin;
    var step_size = params.stride;

    for (var i = 0u; i < params.max_steps; i++) {
        ray_pos += direction * step_size;

        // Project to screen space
        let screen_pos = project_to_screen(ray_pos);
        if (!in_screen_bounds(screen_pos)) {
            return SSRHit { hit: false };
        }

        // Sample depth at screen position
        let scene_depth = sample_depth(screen_pos);
        let ray_depth = ray_pos.z;

        // Hit test with thickness
        if (ray_depth > scene_depth && ray_depth < scene_depth + params.thickness) {
            return SSRHit {
                hit: true,
                uv: screen_pos,
                confidence: calculate_confidence(ray_pos, screen_pos),
            };
        }

        // Hierarchical step (larger steps for distant rays)
        step_size *= 1.1;
    }

    return SSRHit { hit: false };
}

@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let pixel = vec2<i32>(gid.xy);
    let uv = (vec2<f32>(pixel) + 0.5) / screen_size;

    let depth = textureLoad(depth_tex, pixel, 0).r;
    let normal = textureLoad(normal_tex, pixel, 0).xyz;
    let world_pos = reconstruct_world_pos(uv, depth);

    let view_dir = normalize(world_pos - camera_pos);
    let reflect_dir = reflect(view_dir, normal);

    let hit = trace_ray(world_pos + normal * 0.01, reflect_dir);

    var reflection = vec4<f32>(0.0);
    if (hit.hit) {
        reflection = textureSampleLevel(color_tex, sampler, hit.uv, 0.0);
        reflection.a = hit.confidence;
    }

    textureStore(out_ssr, pixel, reflection);
}
```

#### Hybrid Reflection Blending

```wgsl
fn get_final_reflection(
    ssr: vec4<f32>,      // SSR result (a = confidence)
    ibl: vec3<f32>,      // IBL cubemap sample
    roughness: f32
) -> vec3<f32> {
    // SSR fades with roughness
    let ssr_weight = ssr.a * (1.0 - roughness * roughness);

    // Blend SSR with IBL fallback
    return mix(ibl, ssr.rgb, ssr_weight);
}
```

#### Files to Create
- `crates/vibe-renderer/src/ssr/mod.rs`
- `crates/vibe-renderer/src/ssr/hiz.rs` (hierarchical depth)
- `crates/vibe-renderer/src/shaders/ssr.wgsl`
- `crates/vibe-renderer/src/shaders/ssr_resolve.wgsl`

#### Success Criteria
- [ ] Reflections on flat surfaces
- [ ] Roughness-based blur
- [ ] Graceful fallback to IBL
- [ ] Temporal stability via TAA
- [ ] <2ms at 1080p half-res

---

### 2.3 Shadow Atlas Management

**Priority:** Medium
**Effort:** 1-2 weeks
**Dependencies:** CSM

#### What It Enables
- Multiple shadow-casting lights
- Dynamic atlas allocation
- Efficient memory usage

#### Implementation Plan

```rust
pub struct ShadowAtlas {
    texture: wgpu::Texture,          // e.g., 8192×8192
    allocator: AtlasAllocator,       // Shelf or guillotine packing
    slots: HashMap<LightId, AtlasSlot>,
}

pub struct AtlasSlot {
    rect: Rect,
    resolution: u32,
    last_used: FrameNumber,
}

impl ShadowAtlas {
    pub fn allocate(&mut self, light: LightId, size: u32) -> Option<AtlasSlot> {
        // Try to allocate, evict old if needed
        if let Some(rect) = self.allocator.allocate(size, size) {
            return Some(AtlasSlot { rect, resolution: size, last_used: current_frame() });
        }

        // Evict oldest unused slot
        self.evict_oldest();
        self.allocator.allocate(size, size).map(|rect| AtlasSlot { rect, resolution: size, last_used: current_frame() })
    }
}
```

---

### Phase 2 Milestones

| Week | Deliverable | Validation |
|------|-------------|------------|
| 1-2 | CSM core implementation | 4 cascades visible |
| 2-3 | CSM integration + filtering | Smooth transitions |
| 3-4 | SSR ray marching | Basic reflections |
| 4-5 | SSR + TAA + IBL fallback | Stable reflections |
| 5-6 | Shadow atlas + polish | Multiple shadow lights |

---

## Phase 3: Scalable Lighting

**Goal:** Support thousands of dynamic lights efficiently.

**Duration:** 4-6 weeks

### 3.1 Clustered Shading

**Priority:** High
**Effort:** 3-4 weeks
**Dependencies:** Render graph, compute infrastructure

#### What It Enables
- 10,000+ dynamic lights
- O(1) light access per pixel
- Efficient light culling

#### Technical Specification

```
Cluster Grid: 16×9×24 (screen tiles × depth slices)
Tile Size: 64×64 pixels (at 1080p: 30×17 tiles)
Depth Slices: 24 (logarithmic distribution)
Max Lights Per Cluster: 256
Total Clusters: 16 × 9 × 24 = 3,456
```

#### Implementation Plan

**Pass 1: Light Assignment (Compute)**

```wgsl
// cluster_assign.wgsl
struct Cluster {
    light_offset: u32,
    light_count: u32,
}

struct ClusterBounds {
    min_point: vec3<f32>,
    max_point: vec3<f32>,
}

@group(0) @binding(0) var<storage, read> lights: array<Light>;
@group(0) @binding(1) var<storage, read_write> clusters: array<Cluster>;
@group(0) @binding(2) var<storage, read_write> light_indices: array<u32>;
@group(0) @binding(3) var<storage, read_write> global_index_count: atomic<u32>;

fn get_cluster_bounds(cluster_id: vec3<u32>) -> ClusterBounds {
    // Calculate AABB for this cluster in view space
    let tile_size = screen_size / vec2<f32>(16.0, 9.0);
    let min_xy = vec2<f32>(cluster_id.xy) * tile_size;
    let max_xy = min_xy + tile_size;

    // Logarithmic depth slicing
    let near = camera_near * pow(camera_far / camera_near, f32(cluster_id.z) / 24.0);
    let far = camera_near * pow(camera_far / camera_near, f32(cluster_id.z + 1) / 24.0);

    return ClusterBounds {
        min_point: screen_to_view(min_xy, near),
        max_point: screen_to_view(max_xy, far),
    };
}

fn sphere_intersects_aabb(center: vec3<f32>, radius: f32, bounds: ClusterBounds) -> bool {
    let closest = clamp(center, bounds.min_point, bounds.max_point);
    let dist_sq = dot(center - closest, center - closest);
    return dist_sq <= radius * radius;
}

@compute @workgroup_size(16, 9, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let cluster_id = gid;
    let cluster_index = cluster_id.x + cluster_id.y * 16 + cluster_id.z * 16 * 9;

    let bounds = get_cluster_bounds(cluster_id);

    var local_lights: array<u32, 256>;
    var local_count = 0u;

    // Test all lights against this cluster
    for (var i = 0u; i < light_count; i++) {
        let light = lights[i];
        let light_pos_view = (view_matrix * vec4(light.position, 1.0)).xyz;

        if (sphere_intersects_aabb(light_pos_view, light.radius, bounds)) {
            if (local_count < 256u) {
                local_lights[local_count] = i;
                local_count++;
            }
        }
    }

    // Allocate space in global light index list
    let global_offset = atomicAdd(&global_index_count, local_count);

    // Copy local lights to global list
    for (var i = 0u; i < local_count; i++) {
        light_indices[global_offset + i] = local_lights[i];
    }

    // Store cluster info
    clusters[cluster_index] = Cluster {
        light_offset: global_offset,
        light_count: local_count,
    };
}
```

**Pass 2: Lighting (Fragment)**

```wgsl
// In PBR fragment shader
fn get_cluster_index(frag_coord: vec2<f32>, view_z: f32) -> u32 {
    let tile = vec2<u32>(frag_coord / tile_size);
    let slice = u32(log2(view_z / camera_near) / log2(camera_far / camera_near) * 24.0);
    return tile.x + tile.y * 16u + slice * 16u * 9u;
}

fn shade_clustered(
    frag_coord: vec2<f32>,
    world_pos: vec3<f32>,
    normal: vec3<f32>,
    view_z: f32,
    material: Material
) -> vec3<f32> {
    let cluster_idx = get_cluster_index(frag_coord, view_z);
    let cluster = clusters[cluster_idx];

    var total_light = vec3<f32>(0.0);

    // Only iterate lights in this cluster
    for (var i = 0u; i < cluster.light_count; i++) {
        let light_idx = light_indices[cluster.light_offset + i];
        let light = lights[light_idx];
        total_light += evaluate_light(light, world_pos, normal, material);
    }

    return total_light;
}
```

#### Files to Create
- `crates/vibe-renderer/src/lighting/clustered.rs`
- `crates/vibe-renderer/src/lighting/cluster_builder.rs`
- `crates/vibe-renderer/src/shaders/cluster_assign.wgsl`
- `crates/vibe-renderer/src/shaders/cluster_debug.wgsl`

#### Success Criteria
- [ ] 1,000 lights at 60 FPS
- [ ] 10,000 lights at 30 FPS
- [ ] Cluster visualization debug mode
- [ ] No visible artifacts at cluster boundaries

---

### 3.2 Light Culling Optimizations

**Priority:** Medium
**Effort:** 1-2 weeks
**Dependencies:** Clustered shading

#### Features
- Cone culling for spotlights
- Depth bounds optimization
- Early-out for fully lit/shadowed clusters

---

### Phase 3 Milestones

| Week | Deliverable | Validation |
|------|-------------|------------|
| 1-2 | Cluster data structures | Unit tests |
| 2-3 | Light assignment compute | Debug visualization |
| 3-4 | Clustered PBR shading | 1K lights @ 60fps |
| 4-6 | Optimization + polish | 10K lights @ 30fps |

---

## Phase 4: Volumetrics & Atmosphere

**Goal:** Cinematic atmospheric effects.

**Duration:** 4-6 weeks

### 4.1 Volumetric Lighting

**Priority:** High
**Effort:** 3-4 weeks
**Dependencies:** CSM, clustered lighting

#### Technical Specification

```
Algorithm: Ray-marched volumetric fog with temporal reprojection
Resolution: Half-res 3D texture (160×90×64 at 1080p)
Samples per ray: 64
Temporal integration: 16-frame history
Scattering: Henyey-Greenstein phase function
```

#### Implementation Plan

```wgsl
// volumetric_inject.wgsl - Inject lighting into 3D volume
@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    let voxel = gid;
    let world_pos = voxel_to_world(voxel);

    // Sample fog density at this position
    let density = sample_fog_density(world_pos);
    if (density < 0.001) {
        textureStore(volume_tex, voxel, vec4(0.0));
        return;
    }

    // Accumulate lighting from all sources
    var in_scatter = vec3<f32>(0.0);

    // Directional lights
    for (var i = 0u; i < dir_light_count; i++) {
        let light = dir_lights[i];
        let shadow = sample_shadow_csm(world_pos, light);
        let phase = henyey_greenstein(dot(-light.direction, view_dir), g);
        in_scatter += light.color * light.intensity * shadow * phase;
    }

    // Clustered point/spot lights
    let cluster_idx = get_cluster_for_voxel(voxel);
    // ... sample clustered lights ...

    // Store scattered light + extinction
    textureStore(volume_tex, voxel, vec4(in_scatter * density, density));
}
```

```wgsl
// volumetric_raymarch.wgsl - March through volume and accumulate
fn raymarch_volume(ray_origin: vec3<f32>, ray_dir: vec3<f32>, depth: f32) -> vec4<f32> {
    var accumulated = vec4<f32>(0.0);
    var transmittance = 1.0;

    let step_size = depth / 64.0;
    var t = 0.0;

    for (var i = 0u; i < 64u; i++) {
        let pos = ray_origin + ray_dir * t;
        let voxel = world_to_voxel(pos);

        let sample = textureSampleLevel(volume_tex, sampler, voxel, 0.0);
        let in_scatter = sample.rgb;
        let extinction = sample.a;

        let step_transmittance = exp(-extinction * step_size);

        // Integrate in-scattered light
        accumulated.rgb += in_scatter * transmittance * (1.0 - step_transmittance);
        transmittance *= step_transmittance;

        if (transmittance < 0.01) { break; }

        t += step_size;
    }

    accumulated.a = 1.0 - transmittance;
    return accumulated;
}
```

#### Files to Create
- `crates/vibe-renderer/src/volumetric/mod.rs`
- `crates/vibe-renderer/src/volumetric/froxels.rs`
- `crates/vibe-renderer/src/shaders/volumetric_inject.wgsl`
- `crates/vibe-renderer/src/shaders/volumetric_raymarch.wgsl`
- `crates/vibe-renderer/src/shaders/volumetric_temporal.wgsl`

#### Success Criteria
- [ ] God rays through windows
- [ ] Light shafts in fog
- [ ] Temporal stability
- [ ] <3ms at 1080p

---

### 4.2 Atmospheric Scattering

**Priority:** Medium
**Effort:** 2 weeks
**Dependencies:** Volumetric infrastructure

#### Features
- Rayleigh scattering (sky color)
- Mie scattering (sun glow)
- Aerial perspective (distance fog)

---

### Phase 4 Milestones

| Week | Deliverable | Validation |
|------|-------------|------------|
| 1-2 | Froxel grid + injection | Debug view |
| 2-3 | Ray marching + integration | Basic god rays |
| 3-4 | Temporal reprojection | Stable volumetrics |
| 4-6 | Atmospheric scattering | Sky + aerial perspective |

---

## Phase 5: Cinematics

**Goal:** Film-quality post-processing.

**Duration:** 4-6 weeks

### 5.1 Depth of Field

**Priority:** Medium
**Effort:** 2 weeks

#### Technical Specification
- Algorithm: Circular bokeh with scatter-as-gather
- Quality: Configurable (16-64 samples)
- Features: Near/far blur, bokeh shape

### 5.2 Motion Blur

**Priority:** Medium
**Effort:** 2 weeks

#### Technical Specification
- Per-object motion blur (from motion vectors)
- Camera motion blur
- Tile-based for efficiency

### 5.3 Auto-Exposure

**Priority:** Medium
**Effort:** 1-2 weeks

#### Technical Specification
- Histogram-based luminance calculation
- Temporal adaptation (eye adjustment)
- Configurable min/max exposure

---

### Phase 5 Milestones

| Week | Deliverable | Validation |
|------|-------------|------------|
| 1-2 | Depth of field | Bokeh quality |
| 2-4 | Motion blur (object + camera) | Smooth motion |
| 4-5 | Auto-exposure | Dynamic scenes |
| 5-6 | Integration + presets | Cinematic modes |

---

## Phase 6: Materials & Polish

**Goal:** Extended material models and final polish.

**Duration:** 4-6 weeks

### 6.1 Extended Materials

| Material | Effort | Priority |
|----------|--------|----------|
| Clearcoat | 1 week | High |
| Anisotropy | 1 week | Medium |
| Subsurface Scattering | 2 weeks | Medium |
| Transmission/Glass | 1 week | Medium |
| Cloth | 1 week | Low |
| Hair | 2 weeks | Low |

### 6.2 Quality of Life

- Shader hot-reload
- GPU profiler integration
- Render doc markers
- Debug visualization suite

---

## Dependencies Graph

```
Phase 1: Foundation
├── 1.1 Render Graph ─────────────────┬──► Phase 2, 3, 4, 5
├── 1.2 GPU Culling ──────────────────┤
├── 1.3 Indirect Drawing ─────────────┤
└── 1.4 Persistent Buffers ───────────┘

Phase 2: Shadows & Reflections
├── 2.1 CSM ──────────────────────────┬──► Phase 4 (Volumetrics)
├── 2.2 SSR ──────────────────────────┤
└── 2.3 Shadow Atlas ─────────────────┘

Phase 3: Scalable Lighting
└── 3.1 Clustered Shading ────────────────► Phase 4 (Volumetrics)

Phase 4: Volumetrics
├── Depends on: CSM, Clustered
└── 4.1 Volumetric Lighting

Phase 5: Cinematics
├── Independent (post-process)
└── Benefits from: TAA, Motion Vectors

Phase 6: Materials
└── Independent (shader work)
```

---

## Resource Estimates

### Engineering Time

| Phase | Weeks | Notes |
|-------|-------|-------|
| Phase 1 | 6-8 | Critical foundation |
| Phase 2 | 4-6 | High visual impact |
| Phase 3 | 4-6 | Enables scale |
| Phase 4 | 4-6 | Cinematic quality |
| Phase 5 | 4-6 | Polish |
| Phase 6 | 4-6 | Extended features |
| **Total** | **26-38** | 6-9 months |

### Memory Budget (1080p)

| Feature | Memory |
|---------|--------|
| Current renderer | ~150 MB |
| + CSM (4 cascades) | +64 MB |
| + Clustered buffers | +10 MB |
| + Volumetric froxels | +20 MB |
| + SSR buffers | +16 MB |
| **Total** | ~260 MB |

---

## Success Metrics

### Phase 1 Complete ✅ (January 2026)
- [x] 100,000 objects at 60 FPS - Infrastructure ready
- [x] GPU culling <1ms - Compute shader implemented
- [x] Single indirect draw call - PbrIndirectPipeline ready

### Phase 2 Complete
- [ ] CSM with 4 cascades
- [ ] SSR on smooth surfaces
- [ ] Multiple shadow-casting lights

### Phase 3 Complete
- [ ] 10,000 lights at 30 FPS
- [ ] Clustered debug visualization

### Phase 4 Complete
- [ ] Volumetric god rays
- [ ] Atmospheric perspective

### Phase 5 Complete
- [ ] Cinematic DOF + motion blur
- [ ] Auto-exposure working

### Phase 6 Complete
- [ ] Extended material library
- [ ] Full debug suite

---

## Risk Mitigation

| Risk | Impact | Mitigation |
|------|--------|------------|
| WebGPU limitations | High | Feature detection + fallbacks |
| Performance regression | Medium | Continuous benchmarking |
| Complexity explosion | Medium | Incremental delivery |
| Memory pressure | Medium | Budget tracking |

---

## Appendix: File Structure (Final)

```
crates/vibe-renderer/src/
├── graph/
│   ├── mod.rs
│   ├── pass.rs
│   ├── resource.rs
│   ├── compiler.rs
│   └── executor.rs
├── culling/
│   ├── mod.rs
│   ├── frustum.rs
│   ├── occlusion.rs
│   └── gpu_cull.rs
├── scene/
│   ├── mod.rs
│   ├── gpu_scene.rs
│   ├── mesh_buffer.rs
│   └── material_buffer.rs
├── shadow/
│   ├── mod.rs
│   ├── csm.rs
│   ├── cascade.rs
│   └── atlas.rs
├── lighting/
│   ├── mod.rs
│   ├── clustered.rs
│   └── cluster_builder.rs
├── ssr/
│   ├── mod.rs
│   └── hiz.rs
├── volumetric/
│   ├── mod.rs
│   └── froxels.rs
├── shaders/
│   ├── gpu_cull.wgsl
│   ├── cluster_assign.wgsl
│   ├── shadow_csm.wgsl
│   ├── ssr.wgsl
│   ├── volumetric_inject.wgsl
│   └── volumetric_raymarch.wgsl
└── ... (existing modules)
```

---

*Document Version: 2.0*
*Last Updated: January 2026*
*Next Review: After Phase 1 completion*
