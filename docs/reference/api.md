# API Documentation

The API reference is generated from the doc comments in the source with `rustdoc`. It is not published; build it locally:

```bash
cargo doc --no-deps --open
```

This builds the documentation of every crate in the workspace and opens it in the browser. The output is in `target/doc`.

## Crates

Games depend on `vibe-engine`, which re-exports the others.

| Crate | Contents | Re-exported as |
|---|---|---|
| `vibe-engine` | The `Game` builder, the connection between the ECS and the renderer, the fly camera, the prelude | |
| `vibe-core` | `App`, plugins, `Time`, transforms and hierarchy, the window | `vibe_engine::core` |
| `vibe-renderer` | Renderer, lights, materials, meshes, render settings | `vibe_engine::renderer` |
| `vibe-input` | `Keyboard`, `Mouse`, `Touches`, input actions, recorded input | `vibe_engine::input` |
| `vibe-physics` | Rigid body and collider components, the Rapier world, in 3D | `vibe_engine::physics` |
| `vibe-physics-2d` | The same in 2D ([Physics in 2D](../systems/physics.md#physics-in-2d)) | not re-exported: a game that wants it depends on it |
| `vibe-scene` | `SceneDocument`, the entity builder, the spawner | `vibe_engine::scene` |
| `vibe-assets` | Texture and glTF loading, asset identifiers, the asset pack format | `vibe_engine::assets` |
| `vibe-audio` | `AudioSource`, `AudioListener`, `AudioVolumes`, `AudioPlugin`, `AudioOutput` | `vibe_engine::audio` |
| `vibe-text` | Fonts and text layout; the engine draws text with it | not re-exported, except `FontFile` in the prelude |
| `vibe-editor` | The scene editor, a binary | not re-exported |

## The prelude

```rust,ignore
use vibe_engine::prelude::*;
```

brings in what most games need:

| Group | Items |
|---|---|
| Math | `Vec2`, `Vec3`, `Vec4`, `Quat`, `Mat4`, `Color` |
| App | `App`, `Plugin`, `CorePlugin`, `Phase`, `Game`, `Time`, `FixedTime`, `WindowConfig`, `DefaultPlugins` |
| Transforms | `Transform`, `GlobalTransform`, `Parent`, `Children`, `Name` |
| Rendering | `Camera`, `Projection`, `Mesh`, `Material`, `RenderConfig` (`RenderConfig::for_2d()` for a [2D game](../rendering/overview.md#a-2d-game)), `FlyCameraPlugin` |
| Lights | `AmbientLight`, `DirectionalLight`, `PointLight`, `SpotLight` |
| Sprites | `Sprite`, `PictureRect`, `PixelArtView`, `SpriteAnimation`, `SpriteAnimationEnded`, `Sheet` |
| Text | `TextOnScreen`, `TextInWorld`, `TextLook`, `TextAlign`, `ScreenPlace`, `TextFacing`, `TextUnits`, `TextLight` |
| Menus | `Menu`, `MenuLook`, `BoxLook`, `MenuState`, `MenuPressed`, `MenuUnits` |
| Input | `Keyboard`, `Mouse`, `Touches`, `KeyCode`, `MouseButton`, `InputActions`, `CursorGrab`, `InputRecorder`, `InputPlayer`, `InputRecording`, `CameraView`, `Ray` |
| Physics | `RigidBodyType`, `Collider`, `ColliderShape`, `Velocity`, `ExternalForce`, `ExternalImpulse`, `GravityScale`, `Damping`, `PhysicsConfig`, `PhysicsPlugin` |
| Scenes | `SceneDocument`, `SceneBuilderExt`, `EntityBuilder`, `SceneSpawner` |
| ECS | `Component`, `Resource`, `Entity`, `World`, `Commands`, `Query`, `Res`, `ResMut`, `OptionalRes`, `SystemOrder`, `With`, `Without`, and the macros `component!`, `resource!`, `event!`, `system_group!` |

The whole list of ECS names is `vibe_engine::ecs`, with the macros that declare the types and groups of systems of a game ([Entity Component System](../architecture/ecs.md)). Lower-level types such as `RenderContext` and `PhysicsWorld` are in `vibe_engine::advanced`.

Many examples in the doc comments are marked `ignore` and are not compiled, so some of them are out of date. The examples under `examples/` are compiled by CI and are the reliable reference.
