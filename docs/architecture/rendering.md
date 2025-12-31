# Rendering Architecture

Vibe uses WebGPU (via `wgpu`) for cross-platform GPU rendering. This document covers the rendering pipeline architecture.

## Overview

```
┌─────────────────────────────────────────────────────────────┐
│                    Rendering Pipeline                        │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│  ┌──────────┐   ┌──────────┐   ┌──────────┐   ┌──────────┐ │
│  │  Scene   │ → │ Prepare  │ → │  Render  │ → │ Present  │ │
│  │  Data    │   │ Uniforms │   │  Pass    │   │  Frame   │ │
│  └──────────┘   └──────────┘   └──────────┘   └──────────┘ │
│                                                              │
└─────────────────────────────────────────────────────────────┘
```

## GPU Initialization

### RenderContext

The `RenderContext` manages all GPU resources:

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
1. Create wgpu Instance
2. Request Adapter (GPU selection)
3. Request Device and Queue
4. Create Surface from window
5. Configure swap chain format
```

## Shaders

### WGSL Shaders

Vibe uses WGSL (WebGPU Shading Language):

```wgsl
// Vertex shader
struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) uv: vec2<f32>,
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = camera.view_proj * model.transform * vec4(in.position, 1.0);
    out.world_normal = (model.transform * vec4(in.normal, 0.0)).xyz;
    out.uv = in.uv;
    return out;
}

// Fragment shader
@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return material.color;
}
```

### Shader Loading

Shaders are embedded at compile time:

```rust
const UNLIT_SHADER: &str = include_str!("shaders/unlit.wgsl");

let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
    label: Some("Unlit Shader"),
    source: wgpu::ShaderSource::Wgsl(UNLIT_SHADER.into()),
});
```

## Vertex Format

### Vertex Structure

```rust
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}
```

### Vertex Buffer Layout

```rust
impl Vertex {
    pub fn layout() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // Position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // Normal
                wgpu::VertexAttribute {
                    offset: 12,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // UV
                wgpu::VertexAttribute {
                    offset: 24,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
            ],
        }
    }
}
```

## Render Pipeline

### Pipeline Structure

```rust
pub struct UnlitPipeline {
    pub pipeline: wgpu::RenderPipeline,
    pub camera_bind_group_layout: wgpu::BindGroupLayout,
    pub model_bind_group_layout: wgpu::BindGroupLayout,
}
```

### Bind Groups

| Group | Binding | Data |
|-------|---------|------|
| 0 | 0 | Camera uniform (view-projection) |
| 1 | 0 | Model uniform (transform, color) |

### Uniforms

```rust
#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CameraUniform {
    pub view_proj: [[f32; 4]; 4],
}

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ModelUniform {
    pub transform: [[f32; 4]; 4],
    pub color: [f32; 4],
}
```

## Mesh System

### MeshData

CPU-side mesh data:

```rust
pub struct MeshData {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}
```

### GpuMesh

GPU-uploaded mesh:

```rust
pub struct GpuMesh {
    pub vertex_buffer: wgpu::Buffer,
    pub index_buffer: wgpu::Buffer,
    pub index_count: u32,
}
```

### Procedural Primitives

Built-in primitive generation:

```rust
// Create a cube
let cube = MeshData::cube(1.0);

// Create a plane
let plane = MeshData::plane(10.0, 10.0);

// Create a sphere (future)
let sphere = MeshData::sphere(1.0, 32, 16);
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

## Material System

### Material Component

```rust
#[derive(Component)]
pub struct Material {
    pub color: [f32; 4],        // RGBA
    pub metallic: f32,          // 0.0 - 1.0
    pub roughness: f32,         // 0.0 - 1.0
    pub emissive: [f32; 3],     // RGB emissive
}
```

### Future: PBR Materials

Planned physically-based rendering:

- Albedo texture
- Normal map
- Metallic-roughness map
- Ambient occlusion
- Emissive map

## Render Loop

### Frame Rendering

```rust
fn render_frame(world: &World, ctx: &RenderContext) {
    // 1. Get surface texture
    let output = ctx.surface.get_current_texture()?;
    let view = output.texture.create_view(&Default::default());

    // 2. Create command encoder
    let mut encoder = ctx.device.create_command_encoder(&Default::default());

    // 3. Begin render pass
    let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear_color),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
    });

    // 4. Draw meshes
    for (transform, mesh, material) in query.iter() {
        render_pass.set_pipeline(&pipeline);
        render_pass.set_bind_group(0, &camera_bind_group, &[]);
        render_pass.set_bind_group(1, &model_bind_group, &[]);
        render_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
        render_pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        render_pass.draw_indexed(0..mesh.index_count, 0, 0..1);
    }

    // 5. Submit and present
    drop(render_pass);
    ctx.queue.submit(std::iter::once(encoder.finish()));
    output.present();
}
```

## Performance Considerations

### Draw Call Batching

Future optimization: batch entities with same material/mesh.

### GPU Buffer Updates

- Use staging buffers for large updates
- Minimize uniform buffer updates per frame
- Consider dynamic uniform buffers

### Memory Management

- Reuse GPU buffers when possible
- Implement resource pooling for temporary buffers
- Track GPU memory usage
