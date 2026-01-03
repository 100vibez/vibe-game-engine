# Rendering Architecture

Vibe uses WebGPU (via `wgpu`) for cross-platform GPU rendering. This document covers the core rendering architecture and data structures.

## Overview

```
┌─────────────────────────────────────────────────────────────────────────────┐
│                         Vibe Rendering Pipeline                              │
├─────────────────────────────────────────────────────────────────────────────┤
│                                                                             │
│  ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐ │
│  │  Shadow  │ → │   PBR    │ → │  Skybox  │ → │  Post-   │ → │  Output  │ │
│  │   Pass   │   │  Forward │   │   Pass   │   │ Process  │   │  Frame   │ │
│  └──────────┘   └──────────┘   └──────────┘   └──────────┘   └──────────┘ │
│       │              │              │              │              │        │
│       ▼              ▼              ▼              ▼              ▼        │
│   Depth Map     HDR Color      Cube Map      SSAO/Bloom     sRGB Output   │
│                                               Tonemap/AA                   │
│                                                                             │
└─────────────────────────────────────────────────────────────────────────────┘
```

## GPU Initialization

### RenderContext

The `RenderContext` manages all core GPU resources:

```rust
pub struct RenderContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: wgpu::Surface,
    pub surface_config: wgpu::SurfaceConfiguration,
}
```

### Initialization Flow

```
1. Create wgpu Instance (WebGPU backend)
2. Request Adapter (GPU selection)
3. Request Device and Queue
4. Create Surface from window
5. Configure swap chain format (Bgra8UnormSrgb)
```

## Vertex Format

### Vertex Structure

The vertex format includes tangent data for normal mapping:

```rust
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],   // World-space position
    pub normal: [f32; 3],     // Surface normal
    pub uv: [f32; 2],         // Texture coordinates
    pub tangent: [f32; 4],    // xyz = tangent, w = handedness
}
```

### Vertex Buffer Layout

| Location | Attribute | Format | Offset |
|----------|-----------|--------|--------|
| 0 | Position | Float32x3 | 0 |
| 1 | Normal | Float32x3 | 12 |
| 2 | UV | Float32x2 | 24 |
| 3 | Tangent | Float32x4 | 32 |

**Total stride: 48 bytes**

### Tangent Space

The tangent vector is stored as vec4:
- `xyz` = Tangent direction (perpendicular to normal, aligned with UV.x)
- `w` = Handedness (+1 or -1) for bitangent calculation

Bitangent is computed in shader:
```wgsl
let bitangent = cross(normal, tangent.xyz) * tangent.w;
```

## Bind Group Layout

The renderer uses 6 bind groups for efficient resource binding:

| Group | Purpose | Contents | Update Frequency |
|-------|---------|----------|------------------|
| 0 | Camera | View-projection matrix, camera position | Per-frame |
| 1 | Lighting | Light arrays, ambient color | Per-frame |
| 2 | Model | Transform, material properties | Per-object |
| 3 | Shadows | Shadow map, light matrix, bias | Per-frame |
| 4 | Material Textures | Albedo, normal, metallic-roughness | Per-material |
| 5 | IBL | BRDF LUT, irradiance, prefilter maps | Per-scene |

### Group 0: Camera Uniform

```rust
#[repr(C)]
pub struct CameraUniform {
    pub view_proj: [[f32; 4]; 4],    // Combined view-projection
    pub camera_position: [f32; 3],    // World-space camera pos
    pub _padding: f32,
}
```

### Group 1: Lighting Uniform

```rust
#[repr(C)]
pub struct LightingUniform {
    pub ambient_color: [f32; 3],
    pub ambient_intensity: f32,
    pub num_directional_lights: u32,
    pub num_point_lights: u32,
    pub num_spot_lights: u32,
    pub _padding: u32,
    pub directional_lights: [DirectionalLight; 4],
    pub point_lights: [PointLight; 64],
    pub spot_lights: [SpotLight; 32],
}
```

### Group 2: Model Uniform

```rust
#[repr(C)]
pub struct ModelUniform {
    pub model: [[f32; 4]; 4],         // Model transform
    pub normal_matrix: [[f32; 4]; 4], // Inverse transpose
    pub base_color: [f32; 4],         // RGBA
    pub metallic_roughness: [f32; 4], // x=metallic, y=roughness, z=emissive, w=normal_scale
    pub emissive_color: [f32; 4],     // RGB + padding
    pub texture_params: [f32; 4],     // x=flags, y=ao_strength, z=alpha_cutoff
}
```

## Shaders

### WGSL Shaders

All shaders are written in WGSL (WebGPU Shading Language):

| Shader | Purpose | Lines |
|--------|---------|-------|
| `pbr_forward.wgsl` | Main PBR lighting | ~1000 |
| `shadow.wgsl` | Depth-only shadow pass | ~50 |
| `skybox.wgsl` | Cube map environment | ~80 |
| `bloom.wgsl` | HDR bloom extraction | ~200 |
| `tonemapping.wgsl` | Tone mapping operators | ~150 |
| `ssao.wgsl` | Ambient occlusion | ~200 |
| `ssao_blur.wgsl` | AO bilateral blur | ~100 |
| `fxaa.wgsl` | Anti-aliasing | ~200 |

### Shader Loading

Shaders are embedded at compile time:

```rust
const PBR_FORWARD_SHADER: &str = include_str!("shaders/pbr_forward.wgsl");

let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
    label: Some("PBR Forward Shader"),
    source: wgpu::ShaderSource::Wgsl(PBR_FORWARD_SHADER.into()),
});
```

## Mesh System

### MeshData (CPU)

```rust
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
```

### GpuMesh (GPU)

```rust
pub struct GpuMesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub index_count: u32,
}
```

### Procedural Primitives

```rust
// Built-in primitive generation
let cube = MeshData::cube(1.0);
let sphere = MeshData::sphere(1.0, 32, 16);
let plane = MeshData::plane(10.0, 10.0);
let cylinder = MeshData::cylinder(0.5, 2.0, 32);
```

## Camera System

### Camera Component

```rust
#[derive(Component)]
pub struct Camera {
    pub projection: Projection,
    pub clear_color: [f32; 4],
}

pub enum Projection {
    Perspective {
        fov: f32,      // Field of view in degrees
        near: f32,     // Near clip plane
        far: f32,      // Far clip plane
    },
    Orthographic {
        left: f32,
        right: f32,
        bottom: f32,
        top: f32,
        near: f32,
        far: f32,
    },
}
```

### View-Projection Matrix

```rust
fn compute_view_proj(transform: &GlobalTransform, camera: &Camera, aspect: f32) -> Mat4 {
    let view = transform.compute_matrix().inverse();
    let proj = match camera.projection {
        Projection::Perspective { fov, near, far } => {
            Mat4::perspective_rh(fov.to_radians(), aspect, near, far)
        }
        Projection::Orthographic { left, right, bottom, top, near, far } => {
            Mat4::orthographic_rh(left, right, bottom, top, near, far)
        }
    };
    proj * view
}
```

## Render Loop

### Frame Rendering

```rust
fn render_frame(world: &World, ctx: &RenderContext, render_state: &AutoRenderState) {
    let output = ctx.surface.get_current_texture()?;
    let view = output.texture.create_view(&Default::default());
    let mut encoder = ctx.device.create_command_encoder(&Default::default());

    // 1. Shadow Pass
    render_shadow_pass(&mut encoder, &render_state.shadow_map, world);

    // 2. PBR Forward Pass (to HDR target)
    render_pbr_pass(&mut encoder, &render_state.hdr_target, world);

    // 3. Skybox Pass
    render_skybox(&mut encoder, &render_state.skybox);

    // 4. Post-Processing (SSAO, Bloom, Tonemap, FXAA)
    render_post_process(&mut encoder, &render_state.post_process, &view);

    // 5. Submit and Present
    ctx.queue.submit(std::iter::once(encoder.finish()));
    output.present();
}
```

## Quality Settings

### Quality Presets

```rust
pub enum QualityPreset {
    Low,      // Mobile, integrated GPUs
    Medium,   // Mid-range hardware
    High,     // Gaming GPUs
    Ultra,    // High-end hardware
    Custom,   // User-defined
}
```

### Render Settings

```rust
pub struct RenderSettings {
    pub preset: QualityPreset,
    pub shadows: ShadowSettings,
    pub anti_aliasing: AntiAliasingMode,
    pub tonemapping: Tonemapping,
    pub resolution_scale: f32,
    pub vsync: VsyncMode,
}
```

## Memory Layout

### GPU Memory Usage

| Resource | Format | Size (1080p) |
|----------|--------|--------------|
| HDR Color | RGBA16Float | 16 MB |
| Depth | Depth32Float | 8 MB |
| Shadow Map | Depth32Float | 16 MB (2048²) |
| BRDF LUT | RG16Float | 256 KB |
| Irradiance | RGBA16Float | 48 KB |
| Prefilter | RGBA16Float | ~1.3 MB |

### Buffer Alignment

- Uniform buffers: 256-byte aligned
- Storage buffers: 256-byte row alignment
- Texture rows: 256-byte aligned for copies

## Performance Considerations

### Draw Call Optimization

- Materials batched by pipeline state
- Textures bound per-material, not per-object
- Uniform buffers use dynamic offsets

### GPU Buffer Updates

- Use staging buffers for large updates
- Minimize uniform buffer updates per frame
- IBL textures generated once on GPU

### Future Optimizations

- Instance rendering (planned)
- GPU-driven culling (planned)
- Clustered lighting (planned)
