# vibe-renderer

WebGPU-based 3D rendering for the Vibe game engine.

## Overview

`vibe-renderer` provides GPU rendering capabilities:

- **WebGPU Backend** - Cross-platform GPU access via `wgpu`
- **Camera System** - Perspective and orthographic projections
- **Mesh Rendering** - Vertex buffers, index buffers, primitives
- **Material System** - Colors and surface properties
- **Shader Pipeline** - WGSL shader compilation and management

## Features

### Components

| Component | Description |
|-----------|-------------|
| `Camera` | Camera projection and clear color |
| `Mesh` | 3D geometry (primitives or assets) |
| `Material` | Surface color and PBR properties |

### Types

| Type | Description |
|------|-------------|
| `RenderContext` | GPU device, queue, surface |
| `Vertex` | Position, normal, UV |
| `MeshData` | CPU-side mesh data |
| `GpuMesh` | GPU-uploaded mesh buffers |
| `UnlitPipeline` | Basic unlit render pipeline |
| `Projection` | Perspective/Orthographic enum |

## Usage

### Plugin Setup

```rust
use vibe_core::prelude::*;
use vibe_renderer::RenderPlugin;

fn main() {
    App::new()
        .add_plugin(CorePlugin)
        .add_plugin(RenderPlugin)
        .run();
}
```

### Camera

```rust
// Perspective camera
commands.spawn((
    Name::new("Camera"),
    Transform::from_xyz(0.0, 5.0, 10.0).looking_at(Vec3::ZERO),
    Camera {
        projection: Projection::Perspective {
            fov: 60.0,
            near: 0.1,
            far: 1000.0,
        },
        clear_color: [0.1, 0.1, 0.1, 1.0],
    },
));

// Orthographic camera
commands.spawn((
    Name::new("Ortho Camera"),
    Transform::from_xyz(0.0, 10.0, 0.0).looking_at(Vec3::ZERO),
    Camera {
        projection: Projection::Orthographic {
            left: -10.0,
            right: 10.0,
            bottom: -10.0,
            top: 10.0,
            near: 0.1,
            far: 100.0,
        },
        clear_color: [0.0, 0.0, 0.0, 1.0],
    },
));
```

### Meshes

```rust
// Primitive meshes
let cube = Mesh::cube();
let plane = Mesh::plane();

// From asset path
let mesh = Mesh::from_asset("models/character.gltf");

// Spawn renderable entity
commands.spawn((
    Name::new("Cube"),
    Transform::default(),
    Mesh::cube(),
    Material::default(),
));
```

### Materials

```rust
// Basic color
let mat = Material::new([1.0, 0.0, 0.0, 1.0]); // Red

// With properties
let mat = Material {
    color: [0.8, 0.8, 0.8, 1.0],
    metallic: 0.5,
    roughness: 0.3,
    emissive: [0.0, 0.0, 0.0],
};
```

### Procedural Meshes

```rust
// Create mesh data
let vertices = vec![
    Vertex { position: [-1.0, 0.0, -1.0], normal: [0.0, 1.0, 0.0], uv: [0.0, 0.0] },
    Vertex { position: [1.0, 0.0, -1.0], normal: [0.0, 1.0, 0.0], uv: [1.0, 0.0] },
    Vertex { position: [1.0, 0.0, 1.0], normal: [0.0, 1.0, 0.0], uv: [1.0, 1.0] },
    Vertex { position: [-1.0, 0.0, 1.0], normal: [0.0, 1.0, 0.0], uv: [0.0, 1.0] },
];
let indices = vec![0, 1, 2, 0, 2, 3];

let mesh_data = MeshData { vertices, indices };
```

## Shader System

### Built-in Shaders

- **Unlit** - Simple color without lighting
- **Textured** - With texture sampling (planned)
- **PBR** - Physically-based rendering (planned)

### Custom Shaders

```wgsl
// Custom WGSL shader
struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vs_main(@location(0) pos: vec3<f32>) -> VertexOutput {
    var out: VertexOutput;
    out.position = camera.view_proj * vec4(pos, 1.0);
    out.color = vec4(1.0, 0.0, 0.0, 1.0);
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return in.color;
}
```

## Serialization

Components support JSON for editor integration:

```rust
// MeshSource enum
let source = MeshSource::Primitive(PrimitiveType::Cube);
let source = MeshSource::Asset("models/tree.gltf".to_string());

// Serialization
let json = serde_json::to_string(&material)?;
```

## Platform Support

| Platform | Backend |
|----------|---------|
| Windows | DirectX 12 |
| macOS | Metal |
| Linux | Vulkan |
| Web | WebGPU (planned) |

## Dependencies

- `wgpu` - WebGPU implementation
- `bytemuck` - Safe transmutation for GPU buffers
- `vibe-core` - Core ECS and transforms

## Performance Tips

1. **Batch similar materials** - Minimize state changes
2. **Use index buffers** - Share vertices efficiently
3. **Cull off-screen objects** - Don't render invisible geometry
4. **LOD for distant objects** - Reduce polygon count with distance

## License

MIT License - see LICENSE file in repository root.
