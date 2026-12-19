# Renderer Capability Spec (Tiered, Web-first) — v0.1 (2026)

> **Historical record.** This proposal put the web first.
> See the [current renderer design](../../../docs/rendering/design.md) for platform priorities. [January 2026 collection](README.md)

## Goals

- Targets: Windows (DX12/Vulkan), Linux (Vulkan), macOS (Metal), Web (WebGPU)
- Mobile (nice-to-have): Android (Vulkan), iOS (Metal)
- Web-first baseline: every core feature must have a Tier 0 implementation that runs on WebGPU
- AAA-ready architecture: render graph, GPU-driven visibility, streaming, temporal pipeline
- Not in scope (for now): hardware RT (engine must not depend on it)

## Feature Tiers

Tier 0 — Baseline (MUST)

- Bindful “bindless-like” materials: material table + texture arrays/atlases
- GPU-driven rendering: compute cull → indirect draws
- Software texture feedback for streaming (shader-written feedback buffer)
- HDR + temporal history support

Tier 1 — Native Enhanced (SHOULD if supported)

- Subgroup/wave optimizations (if available)
- Larger texture array capacities, higher limits (device-dependent)
- Async compute scheduling where stable

Tier 2 — Native Ultra (OPTIONAL)

- Mesh shaders path (native only) using the same meshlet data
- Optional native binding model experiments (Tier 0 path always remains)

## Render Graph: Required Passes (Baseline)

1. Visibility (compute)

   - frustum cull + HiZ occlusion + LOD select
   - output: VisibleMeshlets[] (compact list)

2. Depth prepass (optional but recommended)

   - output: depth + HiZ pyramid (mips)

3. GBuffer (deferred) OR Forward+ (pick one initially)

   - spec assumes deferred:
     - output: gbuffer0..N, depth (reused), velocity

4. Lighting (compute or pixel)

   - clustered/tiled lights (buffers)
   - output: lit HDR color

5. Transparents

   - forward shading using same material tables

6. Post
   - TAA/TAAU-lite (history)
   - tone map
   - UI composite

## Resource Binding Model (Web-compatible)

Bind Groups (recommended: exactly 3)

BG0: Frame/Scene (stable; bind once per pass)

- Uniform:
  - camera matrices + prev matrices
  - exposure + time + jitter
- Storage:
  - lights buffer
  - clustering buffers / scene globals
- Samplers:
  - fixed small set (linear, point, shadow, etc.)

BG1: Texture Heaps (slow-changing)

- Preferred: 2D array textures per “class”
  - albedo_array, normal_array, orm_array, emissive_array
- Optional:
  - small atlases for decals / UI / small props
- Keep heap count small; avoid per-material texture bindings.

BG2: Tables (frequently accessed, rarely rebound)

- Storage (read-only):
  - MaterialGpu[]
  - InstanceGpu[]
  - DrawGpu[] / MeshletRef[] / VisibleMeshlets[]
- Storage (read-write, per-pass):
  - counters, compaction buffers, indirect args buffers

Binding Rules

- Never bind per-draw textures.
- Draw/instance references material_id, which indexes MaterialGpu.
- Texture sampling uses indices into arrays/atlases.
- Missing textures always map to safe defaults (white, flat normal, black emissive).

## GPU Data Structures (Alignment-safe)

Use #[repr(C)] + bytemuck::{Pod, Zeroable} in Rust. Mirror layouts in WGSL.

FrameUniform (Uniform)

- Rust: #[repr(C)] #[derive(Copy, Clone, Pod, Zeroable)]
  pub struct FrameUniform {
  pub view: [[f32; 4]; 4],
  pub proj: [[f32; 4]; 4],
  pub view_proj: [[f32; 4]; 4],
  pub prev_view_proj: [[f32; 4]; 4],
  pub camera_pos_ws: [f32; 4], // xyz, pad
  pub jitter_xy: [f32; 2],
  pub time_sec: f32,
  pub exposure: f32,
  }

- WGSL (conceptual):
  struct FrameUniform {
  view: mat4x4<f32>;
  proj: mat4x4<f32>;
  view_proj: mat4x4<f32>;
  prev_view_proj: mat4x4<f32>;
  camera_pos_ws: vec4<f32>;
  jitter_xy: vec2<f32>;
  time_sec: f32;
  exposure: f32;
  };
  @group(0) @binding(0) var<uniform> g_frame: FrameUniform;

MaterialGpu (Storage, read-only)

- Rust: #[repr(C)] #[derive(Copy, Clone, Pod, Zeroable)]
  pub struct MaterialGpu {
  pub base_color_factor: [f32; 4],
  pub emissive_factor: [f32; 4],
  pub roughness_metallic: [f32; 2], // roughness, metallic
  pub normal_scale: f32,
  pub flags: u32, // bitfield
  pub tex_albedo: u32,
  pub tex_normal: u32,
  pub tex_orm: u32,
  pub tex_emissive: u32,
  pub \_pad: [u32; 3], // keep 16B multiples
  }

- WGSL:
  struct MaterialGpu {
  base_color_factor: vec4<f32>;
  emissive_factor: vec4<f32>;
  roughness_metallic: vec2<f32>;
  normal_scale: f32;
  flags: u32;
  tex_albedo: u32;
  tex_normal: u32;
  tex_orm: u32;
  tex_emissive: u32;
  \_pad: vec3<u32>;
  };
  @group(2) @binding(0) var<storage, read> g_materials: array<MaterialGpu>;

InstanceGpu (Storage, read-only)

- Rust: #[repr(C)] #[derive(Copy, Clone, Pod, Zeroable)]
  pub struct InstanceGpu {
  pub world: [[f32; 4]; 4],
  pub prev_world: [[f32; 4]; 4],
  pub material_id: u32,
  pub mesh_id: u32,
  pub flags: u32,
  pub \_pad: u32,
  }

## Geometry Format (Meshlets-first)

GPU-side buffers:

- vertex buffers (packed as needed)
- optional index buffer
- MeshletGpu[] (bounds + ranges)
- per-mesh “meshlet range” table

MeshletGpu (Storage, read-only)

- Rust: #[repr(C)] #[derive(Copy, Clone, Pod, Zeroable)]
  pub struct MeshletGpu {
  pub center_os: [f32; 4], // xyz, radius
  pub aabb_min_os: [f32; 4],
  pub aabb_max_os: [f32; 4],
  pub vert_offset: u32,
  pub vert_count: u32,
  pub prim_offset: u32,
  pub prim_count: u32,
  }

## Tier 0 Draw Submission (portable)

Inputs:

- InstanceGpu[]
- MeshletGpu[]
- HiZ pyramid
- Camera matrices

Outputs:

- VisibleMeshlets[] : compact list of (instance_id, meshlet_id)
- IndirectArgs[] : indirect draw commands (optionally bucketed)

Algorithm:

1. Compute pass “CullMeshlets”

   - iterate candidate meshlets (per instance range)
   - frustum test
   - optional cone/backface test
   - HiZ occlusion test
   - if visible: append (instance_id, meshlet_id) to VisibleMeshlets via atomic counter

2. Compute pass “BuildIndirect”

   - transform VisibleMeshlets into IndirectArgs (or grouped buckets)
   - can also compact per-material/per-pipeline lists

3. Render pass “GBuffer”
   - issue indirect draws using IndirectArgs
   - fetch instance/material via indices

## Tier 2 Mesh Shader Path (optional native accelerator)

- Keep the same meshlet data and VisibleMeshlets[].
- Replace “BuildIndirect + indirect draws” with mesh shader dispatch where supported.
- Correctness must never rely on mesh shaders.

## Texture Streaming Feedback (Web-compatible)

Tier 0: Software Feedback Buffer (bitset)

- A storage buffer of u32 words representing virtual pages (tiles) touched this frame.
- Shader computes page_id for each relevant sample and sets a bit:
  - word = page_id / 32
  - bit = page_id % 32
  - atomicOr(feedback[word], 1 << bit)

Sizing:

- feedback_words = ceil(num_pages / 32)
- ring buffer recommended (e.g., 2–3 frames) to hide readback latency

Streaming loop:

1. Clear feedback buffer (or swap to a fresh ring slot)
2. Shading writes feedback bits
3. Copy feedback to readback (or run GPU reduction into request list)
4. CPU updates residency and schedules uploads
5. Update texture array slots / atlas pages and update mapping tables

## Texture Heaps (Baseline Recommendation)

Maintain fixed-size 2D array textures per class:

- albedo_array : SRGB RGBA8 (native may use BCn; keep Tier 0 compatible)
- normal_array : RGBA8 (native may use BC5)
- orm_array : RGBA8 (occlusion/roughness/metallic)
- emissive_array : SRGB RGBA8

Material indices:

- MaterialGpu.tex\_\* stores slot index into the corresponding array.
- Slot 0 reserved for defaults (white/flat normal/black emissive).

Scaling beyond limits:

- Multiple “pages” of arrays:
  - albedo_page0, albedo_page1, ...
- Pack (page, slot) into u32:
  - packed = (page << 16) | slot
- Shader unpacks page and selects correct array (via small fixed set of pages).

## Runtime Tier Selection (Policy)

At startup:

1. Create adapter/device with required Tier 0 features.
2. Query device limits and supported optional features.
3. Select tier:
   - Web: Tier 0
   - Native: Tier 1 by default
   - Native + mesh shader support + user enabled: Tier 2

Pseudo:

- tier = if is_web { Tier0 }
  else if supports_mesh_shaders && settings.enable_mesh_shaders { Tier2 }
  else { Tier1 };

## Pipeline / Shader Management (Anti-stutter Baseline)

- Offline compile as much as possible per target.
- Maintain PSO warmup lists recorded from gameplay sessions:
  - preload pipelines during loading screens
- Budget runtime pipeline creation (N per frame)
- Keep permutation explosion under control:
  - material flags should drive a small set of uber-shaders where possible

## Required Debug Views

- Render graph pass list + GPU timings
- HiZ pyramid visualization
- Visible meshlets count + heatmap
- Material table inspector (IDs → factors + texture slots)
- Streaming feedback heatmap (pages touched)

## Non-negotiable Invariants

- Every feature has a Tier 0 path.
- No system assumes true bindless.
- Mesh shaders are optional accelerators only.
- Web correctness is the baseline correctness.
