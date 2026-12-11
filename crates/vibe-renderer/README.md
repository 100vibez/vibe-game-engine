# vibe-renderer

The renderer of the Vibe game engine, built on `wgpu`.

Most games do not use this crate directly. `vibe-engine` collects cameras, meshes, materials and lights from the ECS and passes them to it. See the [rendering guide](../../docs/rendering/overview.md) for how to use the renderer from a game, and [rendering status](../../devlog/status/rendering.md) for what works.

## What is in this crate

| Module or type | Contents |
|---|---|
| `Camera`, `Mesh`, `Material`, `DirectionalLight`, `PointLight`, `SpotLight`, `AmbientLight` | Components and resources that describe a scene |
| `RenderConfig` | One setting for each slot of the frame: which version does each job, with its settings |
| `RenderFeature`, `FrameFeatures`, `ForwardPlusBuilder` | A part of the picture that adds passes; the features of a frame, chosen from the configuration; the builder that puts them together |
| `graph` | Runs passes in order and manages their textures |
| `pass` | One type per pass, such as `OpaquePass` or `SsaoPass` |
| `csm`, `local_shadows`, `contact_shadows` | Shadows of the sun, of point and spot lights, and where objects touch |
| `sky`, `brdf_lut` | The sky as a background, and the textures for its light |
| `gi` | Indirect light from probes, and the rays that measure it |
| `light_clusters` | The lamps of each block of the view |
| `culling` | Tests of bounds against the view |
| `ssao`, `ssr`, `fog`, `bloom`, `fxaa`, `tonemapping` | The effects of the same name |
| `RenderContext` | GPU device and window surface. `new_headless` works without a window |
| `shaders/` | WGSL sources, compiled into the binary |

## Conventions

- Right-handed world space with +Y up. Cameras look along -Z.
- Depth runs from 0 at the near plane to 1 at the far plane. Depth values are not linear, so shaders convert them to distances before comparing them.
- Shading uses linear HDR colours. TAA works on them, before tone mapping. FXAA works on the finished picture, after it.
- A struct shared with a shader needs the same layout on both sides. The Rust definitions have tests for their size.

## Adding or changing a feature

1. Add or change a test in `crates/vibe-engine/tests/render_features/`. It should fail without your change.
2. Add the pass to its feature in `pipeline_builder/`, and declare what it reads and writes. A new version of a slot is a variant of its setting (`slots.rs`) and a feature, chosen in `FrameFeatures::update`. See [Features and slots](../../docs/rendering/features.md).
3. Update the rendering guide and [rendering status](../../devlog/status/rendering.md).

## License

MIT License - see the LICENSE file in the repository root.
