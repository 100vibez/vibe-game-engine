# Vibe Engine API Redesign

> **Historical record.** This December 2025 plan names files that have since moved or disappeared.
> Use the [API guide](../../docs/reference/api.md) to check exports and features. [Archive index](README.md)

## Overview

This document tracks the API redesign to encapsulate 3rd party dependencies and provide high-level abstractions for game developers.

## Problem Statement

The current API leaks 3rd party dependencies (wgpu, the ECS library, rapier, glam) and requires 200+ lines of boilerplate for simple scenes.

## Target API

```rust
use vibe_engine::prelude::*;

fn main() {
    App::new()
        .add_plugin(DefaultPlugins)
        .add_startup_system(setup)
        .run();
}

fn setup(mut scene: ResMut<SceneDocument>) {
    scene.spawn_camera()
        .position(0.0, 2.0, 4.0)
        .looking_at(Vec3::ZERO)
        .build();

    scene.spawn_cube()
        .position(0.0, 1.0, 0.0)
        .color(Color::RED)
        .with_physics(RigidBodyType::Dynamic)
        .build();
}
```

## Implementation Phases

### Phase 1: Math Module & Color Type ✅
- File: `crates/vibe-engine/src/math.rs`
- Re-export glam types under vibe namespace
- Add Color struct with named constants

### Phase 2: Entity Builder API ✅
- File: `crates/vibe-scene/src/builder.rs`
- Fluent API for spawning entities
- SceneBuilderExt trait for SceneDocument

### Phase 3: Component Registry ✅
- File: `crates/vibe-scene/src/registry.rs`
- Type-erased component spawners
- Extensible serialization

### Phase 4: Rendering Abstraction ✅
- Files: `crates/vibe-renderer/src/render_world.rs`
- Opaque MeshHandle/TextureHandle types
- RenderWorld high-level abstraction

### Phase 5: Clean Prelude ✅
- File: `crates/vibe-engine/src/lib.rs`
- Limited ECS exports (specific types, not the whole prelude of the ECS library)
- Advanced module for power users with escape hatches

### Phase 6: Convenience Bundle ✅
- File: `crates/vibe-engine/src/convenience.rs`
- DefaultPlugins bundle (CorePlugin + RenderPlugin + PhysicsPlugin)
- MinimalPlugins for headless/tests

### Phase 7: Update Examples ✅
- Created `simple-scene` example demonstrating new high-level API
- Examples use `vibe_engine::advanced` for low-level access
- Existing examples (endless-runner, physics-demo) remain functional

### Phase 8: Remove Leaked Dependencies ✅
- Rapier moved to `vibe_physics::advanced` module
- UUID moved to internal (`pub(crate)`) in vibe-core
- UUID exposed via `vibe_engine::advanced::Uuid`
- Color type consolidated in `vibe_engine::math`

## Files to Create

| File | Purpose |
|------|---------|
| `crates/vibe-engine/src/math.rs` | Math types + Color |
| `crates/vibe-engine/src/convenience.rs` | DefaultPlugins |
| `crates/vibe-scene/src/builder.rs` | EntityBuilder |
| `crates/vibe-scene/src/registry.rs` | ComponentRegistry |
| `crates/vibe-renderer/src/render_world.rs` | High-level render API |
| `crates/vibe-renderer/src/systems/auto_render.rs` | Auto-render system |

## Files to Modify

| File | Changes |
|------|---------|
| `crates/vibe-engine/src/lib.rs` | New prelude, advanced module |
| `crates/vibe-scene/src/lib.rs` | Export builder, registry |
| `crates/vibe-scene/src/spawner.rs` | Use ComponentRegistry |
| `crates/vibe-renderer/src/context.rs` | Make wgpu fields pub(crate) |
| `crates/vibe-physics/src/lib.rs` | Remove rapier re-export |

## Success Criteria

- [x] High-level API ready (~95 lines with manual render callback; ~45 lines target when auto-render complete)
- [x] No wgpu types in public API (moved to advanced module)
- [x] No re-export of the whole prelude of the ECS library (limited to specific types)
- [x] No rapier direct re-export (moved to advanced module)
- [x] ComponentRegistry supports extensibility
- [x] EntityBuilder provides fluent API
- [x] DefaultPlugins bundle for quick setup
- [x] Advanced module for power users

## Implementation Complete

All 8 phases of the API redesign have been completed. The new architecture provides:

1. **Clean prelude** - Users import only high-level types via `vibe_engine::prelude::*`
2. **Fluent Entity Builder** - Create scenes with readable, chainable API
3. **Dependency isolation** - wgpu, rapier and the internals of the ECS library hidden from users
4. **Escape hatches** - Power users can access low-level APIs via `vibe_engine::advanced`

### Next Steps (Future Work)
- Implement auto-render system to eliminate manual render callbacks
- This will reduce example code from ~95 lines to ~45 lines

---
*Last Updated: December 2025*
