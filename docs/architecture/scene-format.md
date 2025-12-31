# Scene File Format

Vibe uses a JSON-based scene format for serializing game scenes. This format is designed for both human readability and editor integration.

## File Extension

- `.vibe` - Vibe scene files (JSON format)
- `.json` - Also supported

## Schema Overview

```json
{
  "id": "uuid",
  "name": "Scene Name",
  "description": "Optional description",
  "entities": [...],
  "metadata": {...}
}
```

## Complete Example

```json
{
  "id": "550e8400-e29b-41d4-a716-446655440000",
  "name": "Main Level",
  "description": "The first level of the game",
  "entities": [
    {
      "id": "a1b2c3d4-e5f6-7890-abcd-ef1234567890",
      "name": "Main Camera",
      "transform": {
        "position": [0.0, 5.0, 10.0],
        "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [1.0, 1.0, 1.0]
      },
      "components": {
        "Camera": {
          "projection": {
            "Perspective": {
              "fov": 60.0,
              "near": 0.1,
              "far": 1000.0
            }
          },
          "clear_color": [0.1, 0.1, 0.1, 1.0]
        }
      },
      "enabled": true
    },
    {
      "id": "b2c3d4e5-f6a7-8901-bcde-f23456789012",
      "name": "Player",
      "parent": null,
      "transform": {
        "position": [0.0, 1.0, 0.0],
        "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [1.0, 1.0, 1.0]
      },
      "components": {
        "Mesh": {
          "source": {
            "Primitive": "Cube"
          }
        },
        "Material": {
          "color": [0.2, 0.6, 1.0, 1.0],
          "metallic": 0.0,
          "roughness": 0.5,
          "emissive": [0.0, 0.0, 0.0]
        }
      },
      "tags": ["player", "dynamic"],
      "enabled": true
    },
    {
      "id": "c3d4e5f6-a7b8-9012-cdef-345678901234",
      "name": "Ground",
      "transform": {
        "position": [0.0, 0.0, 0.0],
        "rotation": [0.0, 0.0, 0.0, 1.0],
        "scale": [10.0, 0.1, 10.0]
      },
      "components": {
        "Mesh": {
          "source": {
            "Primitive": "Cube"
          }
        },
        "Material": {
          "color": [0.3, 0.3, 0.3, 1.0],
          "metallic": 0.0,
          "roughness": 0.8,
          "emissive": [0.0, 0.0, 0.0]
        }
      },
      "tags": ["ground", "static"],
      "enabled": true
    }
  ],
  "metadata": {
    "author": "Developer Name",
    "created": "2025-12-30",
    "engine_version": "0.1.0"
  }
}
```

## Field Reference

### SceneDocument

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `id` | UUID | Yes | Unique scene identifier |
| `name` | String | Yes | Human-readable name |
| `description` | String | No | Optional description |
| `entities` | Array | Yes | List of entities |
| `metadata` | Object | No | Custom key-value data |

### EntityData

| Field | Type | Required | Description |
|-------|------|----------|-------------|
| `id` | UUID | Yes | Persistent entity identifier |
| `name` | String | Yes | Entity name |
| `parent` | UUID | No | Parent entity ID (null for root) |
| `transform` | Transform | Yes | Local transform |
| `components` | Object | No | Component data map |
| `enabled` | Boolean | No | Whether entity is active (default: true) |
| `tags` | Array | No | String tags for categorization |

### Transform

| Field | Type | Description |
|-------|------|-------------|
| `position` | [f32; 3] | XYZ position |
| `rotation` | [f32; 4] | XYZW quaternion |
| `scale` | [f32; 3] | XYZ scale |

Default transform:
```json
{
  "position": [0.0, 0.0, 0.0],
  "rotation": [0.0, 0.0, 0.0, 1.0],
  "scale": [1.0, 1.0, 1.0]
}
```

## Component Types

### Camera

```json
{
  "Camera": {
    "projection": {
      "Perspective": {
        "fov": 60.0,
        "near": 0.1,
        "far": 1000.0
      }
    },
    "clear_color": [0.1, 0.1, 0.1, 1.0]
  }
}
```

Or orthographic:

```json
{
  "Camera": {
    "projection": {
      "Orthographic": {
        "left": -10.0,
        "right": 10.0,
        "bottom": -10.0,
        "top": 10.0,
        "near": 0.1,
        "far": 100.0
      }
    },
    "clear_color": [0.0, 0.0, 0.0, 1.0]
  }
}
```

### Mesh

Primitive mesh:
```json
{
  "Mesh": {
    "source": {
      "Primitive": "Cube"
    }
  }
}
```

Available primitives:
- `"Cube"`
- `"Plane"`
- `"Sphere"` (with subdivisions)
- `"Capsule"` (with radius/height)
- `"Cylinder"` (with radius/height)

Asset mesh:
```json
{
  "Mesh": {
    "source": {
      "Asset": "models/character.gltf"
    }
  }
}
```

### Material

```json
{
  "Material": {
    "color": [1.0, 1.0, 1.0, 1.0],
    "metallic": 0.0,
    "roughness": 0.5,
    "emissive": [0.0, 0.0, 0.0]
  }
}
```

## Hierarchy

Parent-child relationships use UUID references:

```json
{
  "entities": [
    {
      "id": "parent-uuid",
      "name": "Parent",
      "parent": null
    },
    {
      "id": "child-uuid",
      "name": "Child",
      "parent": "parent-uuid"
    }
  ]
}
```

## Loading Scenes

### Rust API

```rust
use vibe_scene::{SceneDocument, SceneSpawner};

// Load from file
let scene = SceneDocument::load("level.vibe")?;

// Spawn into world
let entity_map = SceneSpawner::spawn(&mut world, &scene)?;

// Access spawned entities by persistent ID
let player_entity = entity_map.get_entity(player_uuid);
```

### From JSON String

```rust
let json = r#"{ "name": "Test", "entities": [] }"#;
let scene = SceneDocument::from_json(json)?;
```

## Saving Scenes

```rust
// Save to file
scene.save("level.vibe")?;

// To JSON string
let json = scene.to_json()?;
let compact = scene.to_json_compact()?;
```

## Best Practices

1. **Use meaningful entity names** - Helps with debugging and editor use
2. **Keep hierarchies shallow** - Deep nesting can impact transform propagation
3. **Use tags for grouping** - Instead of complex naming conventions
4. **Store scene-level data in metadata** - Game-specific settings, author info
5. **Use relative asset paths** - For portability

## Version Compatibility

The scene format version is tracked in metadata:

```json
{
  "metadata": {
    "format_version": "1.0",
    "engine_version": "0.1.0"
  }
}
```

Future versions will maintain backward compatibility where possible.
