# vibe-scene

Scene serialization and spawning for the Vibe game engine.

## Overview

`vibe-scene` provides scene management:

- **Scene Document** - JSON-based scene format
- **Entity Serialization** - Save/load entity hierarchies
- **Scene Spawning** - Convert scenes to ECS entities
- **Component Data** - Generic component serialization

## Features

### Types

| Type | Description |
|------|-------------|
| `SceneDocument` | Root scene container |
| `EntityData` | Serialized entity data |
| `ComponentData` | JSON component wrapper |
| `SceneSpawner` | Spawns scenes into ECS |
| `EntityIdMap` | UUID to Entity mapping, a resource of the world |
| `SceneHandle`, `InScene` | One spawn of a scene, and the component that says which spawn an entity came from |

## Usage

### Creating Scenes

```rust
use vibe_scene::prelude::*;

// Create empty scene
let mut scene = SceneDocument::new("My Level");

// Add entities
let player_id = scene.create_entity("Player");
let camera_id = scene.create_entity("Camera");

// Create hierarchy
let parent_id = scene.create_entity("Parent");
let child_id = scene.create_child_entity(parent_id, "Child")?;
```

### Modifying Entities

```rust
// Get entity
let entity = scene.get_entity_mut(player_id).unwrap();

// Set transform
entity.transform = Transform::from_xyz(0.0, 1.0, 0.0);

// Add component
scene.set_component(player_id, "Material", &Material::new([1.0, 0.0, 0.0, 1.0]))?;

// Remove entity
scene.remove_entity(enemy_id);

// Remove with children
scene.remove_entity_recursive(parent_id);
```

### Save/Load

```rust
// Save to file
scene.save("levels/level1.vibe")?;

// Load from file
let scene = SceneDocument::load("levels/level1.vibe")?;

// From JSON string
let scene = SceneDocument::from_json(json_string)?;

// To JSON string
let json = scene.to_json()?;
let compact = scene.to_json_compact()?;
```

### Spawning into ECS

```rust
use vibe_scene::{SceneSpawner, EntityIdMap};

fn load_level(world: &mut World) {
    let scene = SceneDocument::load("levels/level1.vibe").unwrap();

    // Spawn all entities. The handle names this spawn.
    let level = SceneSpawner::spawn(world, &scene).unwrap();

    // Access spawned entities by persistent ID, in the map of the world
    if let Some(player_entity) = world.resource::<EntityIdMap>().get_entity(player_uuid) {
        // Do something with player
    }

    // Remove the entities of this spawn, and no others
    SceneSpawner::despawn(world, level).unwrap();
}
```

### Entity ID Mapping

```rust
let mut id_map = EntityIdMap::new();

// Insert mapping
id_map.insert(uuid, entity);

// Lookup
let entity = id_map.get_entity(uuid);
let uuid = id_map.get_id(entity);

// Remove
id_map.remove_by_id(uuid);
id_map.remove_by_entity(entity);
```

### Component Data

```rust
use vibe_scene::ComponentData;

// From value
let data = ComponentData::from_value(&my_component)?;

// To value
let component: MyComponent = data.to_value()?;

// Access JSON
let json = data.as_json();

// Get/set fields
let speed = data.get("speed");
data.set("speed", serde_json::json!(10.0));
```

## Scene Format

```json
{
  "id": "550e8400-e29b-41d4-a716-446655440000",
  "name": "Level 1",
  "entities": [
    {
      "id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
      "name": "Player",
      "transform": {
        "position": [0.0, 1.0, 0.0],
        "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [1.0, 1.0, 1.0]
      },
      "components": {
        "Mesh": { "source": { "Primitive": "Cube" } },
        "Material": { "color": [1.0, 0.0, 0.0, 1.0] }
      }
    }
  ]
}
```

See [Scene Format Documentation](../../docs/scenes/scene-format.md) for full specification.

## Hierarchy Management

```rust
// Create hierarchy
let parent = scene.create_entity("Parent");
let child1 = scene.create_child_entity(parent, "Child1")?;
let child2 = scene.create_child_entity(parent, "Child2")?;

// Reparent
scene.reparent_entity(child1, Some(other_parent))?;
scene.reparent_entity(child2, None)?;  // Make root

// Query hierarchy
let roots: Vec<_> = scene.root_entities().collect();
let children: Vec<_> = scene.children_of(parent).collect();

// Circular reference detection
let result = scene.reparent_entity(parent, Some(child1));
assert!(matches!(result, Err(SceneError::CircularReference(_))));
```

## Error Handling

```rust
use vibe_scene::SceneError;

match scene.create_child_entity(invalid_id, "Child") {
    Ok(id) => println!("Created: {}", id),
    Err(SceneError::EntityNotFound(id)) => println!("Parent not found: {}", id),
    Err(SceneError::CircularReference(id)) => println!("Would create cycle: {}", id),
    Err(e) => println!("Error: {:?}", e),
}
```

## Integration with Editor

The scene format is designed for the Vibe Editor:

1. **UUID Persistence** - Entities keep their IDs across save/load
2. **JSON Format** - Human-readable, easy to diff
3. **Component Flexibility** - Any serializable component supported
4. **Hierarchy Support** - Parent-child relationships preserved

## Dependencies

- `serde`, `serde_json` - JSON serialization
- `uuid` - Unique identifiers
- `vibe-core` - Core components
- `vibe-renderer` - Render components

## License

MIT License - see LICENSE file in repository root.
