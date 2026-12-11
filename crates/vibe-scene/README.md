# vibe-scene

Scenes for the Vibe game engine: their JSON format, building them in code, and spawning them into a world.

## What it offers

| Type | What it is |
|------|------------|
| `SceneDocument` | A scene: a list of entities, with functions to read, write and change it |
| `EntityData`, `ComponentData` | One entity of a scene, and the data of one of its components as JSON |
| `SceneBuilderExt`, `EntityBuilder` | Build entities in code: `scene.spawn_cube().position(0.0, 1.0, 0.0).build()` |
| `InstanceData`, `OverrideData` | A scene inside a scene, and the changes of one instance |
| `SceneSpawner` | Makes the entities of a scene in a world, and removes them again |
| `SceneHandle`, `InScene` | One spawn of a scene, and the component that says which spawn an entity came from |
| `EntityIdMap` | Resource: the entity of each id, for all spawned scenes |
| `EntityRef` | A field of a component that names another entity of its scene |
| `Tags` | Component: the labels of an entity |
| `ComponentRegistry` | Which component type each name in a scene stands for |

A `Game` loads and spawns its scene itself. This crate is for code that works with scenes directly, such as tools and tests.

## Example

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

A component type of a game is registered under the name that scenes use for it:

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

A game does this with `Game::register_component`.

## Not there yet

- There are no settings of a whole scene other than ambient light and fog.
- A scene file that changes on disk is not loaded again by itself.

## Documentation

- [Scene Format](../../docs/scenes/scene-format.md): every field, the checks of the spawner, scenes inside scenes
- [Scene-Driven Games](../../docs/scenes/scene-driven-games.md): the scene of a `Game`, and loading more while it runs
- [Scene Features](../../docs/scenes/scene-features.md): what exists and what is planned

## License

MIT License - see LICENSE file in repository root.
