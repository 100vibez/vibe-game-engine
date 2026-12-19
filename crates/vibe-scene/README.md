# vibe-scene

Use `SceneDocument` to build a scene or read one from JSON. In tools and tests,
`SceneSpawner` creates entities in a world and removes them again. In a game,
`vibe_engine::Game` handles loading and spawning. See
[Scene-Driven Games](https://docs-next.vibe-engine.com/scenes/scene-driven-games)
for loading and changing scenes at runtime.

## Save and spawn a scene

This example builds a small hierarchy, writes it to JSON and finds an entity
by its saved ID after loading. See [Scene Format](https://docs-next.vibe-engine.com/scenes/scene-format)
for the fields and how to nest scenes.

```rust
use vibe_core::ecs::World;
use vibe_core::Transform;
use vibe_scene::{EntityIdMap, SceneBuilderExt, SceneDocument, SceneError, SceneSpawner};

fn main() -> Result<(), SceneError> {
    let mut scene = SceneDocument::new("Level 1");
    scene.spawn_camera().position(0.0, 3.0, 6.0).build();
    let table = scene.spawn_cube().position(0.0, 0.5, 0.0).build();
    scene.spawn_sphere().position(0.0, 1.0, 0.0).parent(table).tag("ball").build();

    // A scene is JSON. `save` and `load` do the same with a file.
    let text = scene.to_json()?;
    let scene = SceneDocument::from_json(&text)?;

    let mut world = World::new();
    let level = SceneSpawner::spawn(&mut world, &scene)?;
    assert_eq!(world.entity_count(), 3);

    // An entity keeps its id, so it is found again after loading.
    let entity = world.resource::<EntityIdMap>().get_entity(table).expect("it was spawned");
    assert_eq!(world.get::<Transform>(entity).map(|place| place.position.y), Some(0.5));

    // Removes the entities of this spawn, and no others.
    SceneSpawner::despawn(&mut world, level)?;
    assert_eq!(world.entity_count(), 0);
    Ok(())
}
```

## Register a component

Register the component under the name used in the scene. The example uses
`ComponentRegistry` directly. In a game, call `Game::register_component`.

```rust
use serde::{Deserialize, Serialize};
use vibe_core::ecs::World;
use vibe_scene::{ComponentRegistry, SceneBuilderExt, SceneDocument, SceneError, SceneSpawner};

#[derive(Serialize, Deserialize)]
struct Health {
    points: u32,
}
vibe_core::component!(Health);

fn main() -> Result<(), SceneError> {
    let mut registry = ComponentRegistry::with_builtins();
    registry.register::<Health>("Health");

    let mut world = World::new();
    world.insert_resource(registry);

    let mut scene = SceneDocument::new("Arena");
    scene.spawn("Hero").component("Health", &Health { points: 10 }).build();
    let arena = SceneSpawner::spawn(&mut world, &scene)?;

    let hero = SceneSpawner::entities(&world, arena)?[0];
    assert_eq!(world.get::<Health>(hero).map(|health| health.points), Some(10));
    Ok(())
}
```

See [Scene Features](https://dev-next.vibe-engine.com/scenes/scene-features)
for supported features and current limits.

## License

MIT License - see LICENSE file in repository root.
