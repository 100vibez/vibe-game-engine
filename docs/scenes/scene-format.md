# Scene Format

A scene is a JSON file that `SceneDocument` reads and writes with `serde`. Its name ends in `.vscene` (REQ-SCENE-032): the editor lists and writes only such files. The engine reads the file of the path that a game gives it and does not look at the ending. The example scene in the repository is `examples/game-from-scene/assets/main.vscene`.

The content is JSON, so a text editor can colour it once it is told that `.vscene` is JSON:

| Where | Setting |
|---|---|
| The web view of GitHub | `*.vscene linguist-language=JSON` in `.gitattributes`. This repository has the line |
| Visual Studio Code | `"files.associations": { "*.vscene": "json" }` in the settings |
| Vim and Neovim | `autocmd BufRead,BufNewFile *.vscene set filetype=json` |

A file names the version of the format in `format_version`; this page describes version 3, which adds a local collider pose to the instance support introduced in version 2. The engine reads and writes version 3. Versionless documents and earlier or later versions are refused ([REQ-SCENE-016](../requirements/scene/REQ-SCENE-016.md)). Fields that the reader does not know are ignored. For a field of a component that the spawner knows, it says so; see [Fields that are not read](#fields-that-are-not-read).

## Example

```json
{
  "format_version": 3,
  "id": "00000000-0000-0000-0000-000000000001",
  "name": "Main Scene",
  "entities": [
    {
      "id": "10000000-0000-0000-0000-000000000001",
      "name": "MainCamera",
      "transform": {
        "position": [0.0, 3.0, 6.0],
        "rotation": [-0.229753, 0.0, 0.0, 0.973249],
        "scale": [1.0, 1.0, 1.0]
      },
      "components": {
        "Camera": {
          "projection": {
            "Perspective": { "fov": 60.0, "near": 0.1, "far": 1000.0 }
          }
        }
      }
    },
    {
      "id": "20000000-0000-0000-0000-000000000001",
      "name": "RedCube",
      "transform": { "position": [0.0, 0.5, 0.0] },
      "components": {
        "Mesh": { "source": { "Primitive": "Cube" } },
        "Material": { "base_color": [1.0, 0.2, 0.2, 1.0], "roughness": 0.5 }
      }
    },
    {
      "id": "40000000-0000-0000-0000-000000000001",
      "name": "Sun",
      "components": {
        "DirectionalLight": {
          "direction": [-0.5, -1.0, -0.3],
          "color": [1.0, 0.95, 0.9],
          "intensity": 1.2,
          "cast_shadows": true
        }
      }
    }
  ]
}
```

## Scene

| Field | Type | Required | Meaning |
|---|---|---|---|
| `format_version` | Whole number | Yes | Version 3, the only version read. The engine writes it as the first field |
| `id` | UUID string | Yes | Identifier of the scene |
| `name` | String | Yes | Name of the scene |
| `description` | String | No | Free text |
| `entities` | Array | No | The entities. Empty if left out |
| `metadata` | Object | No | Any JSON values. The engine stores them and does not read them |

The engine writes a scene in a fixed order: the fields as in these tables, the entities and the tags as the scene has them, and the components of an entity and the metadata sorted by name. A scene that was not changed is written as the same bytes, so a diff shows only what changed ([REQ-SCENE-017](../requirements/scene/REQ-SCENE-017.md)).

## Entity

| Field | Type | Required | Meaning |
|---|---|---|---|
| `id` | UUID string | Yes | Identifier of the entity. Becomes its `EntityId` |
| `name` | String | Yes | Becomes its `Name` |
| `parent` | UUID string | No | `id` of the parent entity. Leave it out for a root entity |
| `instance` | Object | No | `{ "scene": "path" }`, and optionally `overrides`: another scene whose entities are put under this entity, see [A scene inside a scene](#a-scene-inside-a-scene) |
| `transform` | Object | No | Local transform. Identity if left out |
| `components` | Object | No | Component data by component name |
| `enabled` | Boolean | No | Default `true`. An entity with `false` is not spawned, see below |
| `tags` | Array of strings | No | Labels. They become the `Tags` component |

Every `id` and `parent` has to be a valid UUID, or the file is rejected.

### What the spawner checks

The spawner checks the whole scene before it creates anything ([REQ-SCENE-001](../requirements/scene/REQ-SCENE-001.md)). Each of these makes spawning fail with an error that names the entity by id and name, and the world is left as it was:

| Problem | Error |
|---|---|
| Two entities have the same `id` | `SceneError::DuplicateEntity` |
| A `parent` names no entity of the file | `SceneError::DanglingParent` |
| An entity is its own ancestor | `SceneError::ParentCycle` |

Disabled entities are checked like the others. A scene with instances is checked with the entities of its instances put in.

### A scene inside a scene

An entity with the field `instance` is an instance of the scene file that the field names, its source ([REQ-SCENE-018](../requirements/scene/REQ-SCENE-018.md)):

```json
{
  "id": "5b0c8a52-3a0e-4a39-9d0c-0c8c4f1f7a01",
  "name": "Tree by the gate",
  "instance": { "scene": "assets/scenes/tree.vscene" },
  "transform": { "position": [4.0, 0.0, 2.0] }
}
```

- The entity itself is spawned, with its own name, transform, tags and components. Every entity of the source is spawned too. An entity of the source without a parent becomes a child of the instance, so the transform of the instance places the whole source.
- A source can have instances of its own, to any depth. One source can be used by many instances.
- The default file reader resolves relative scene paths from the working directory. Mesh paths use the [asset root](../rendering/basics.md#where-files-are-read-from). The spawner reads the nested scene through the resource `SceneSources` of the world; without one it reads a file. A test, or a game that has its scenes as text in the program, inserts its own with `SceneSources::new`.
- The file keeps the instance as it is written: the entities of the source are not copied into it. `SceneDocument::without_instances` gives the document with all of them put in.
- An entity that is written in a file keeps its `id`. An entity that comes from an instance gets the UUID of version 5 (RFC 9562) with the id of the instance as the namespace and the 16 bytes of its id in the source as the name ([REQ-SCENE-019](../requirements/scene/REQ-SCENE-019.md)). For an instance inside an instance the rule is applied at each level, from the outside in. So the id is the same at every load, and two instances of one source give different ids. `vibe_scene::derived_id` computes it without spawning. An entity of the scene can name such an id as its `parent`.

#### Changes of an instance

An instance can change the entities of its source, with the list `overrides` ([REQ-SCENE-020](../requirements/scene/REQ-SCENE-020.md)). The file stores only the differences: a value that no entry names follows the source, also when the source file changes later.

```json
"instance": {
  "scene": "assets/scenes/crate.vscene",
  "overrides": [
    {
      "entity": ["9d0f6f0e-6d0b-4b7c-8a55-2f0c7a3d1b11"],
      "name": "Red crate",
      "position": [0.0, 0.5, 0.0],
      "set": { "Material": { "base_color": [1.0, 0.0, 0.0, 1.0] } },
      "add": { "PointLight": { "intensity": 2.0 } },
      "remove": ["Collider"]
    }
  ]
}
```

| Field of an entry | Type | What it does |
|---|---|---|
| `entity` | Array of UUID strings | The entity, by the ids on the way to it, each as written in its own file. For an entity of the source: its id. For an entity of an instance inside the source: the id of that inner instance, then the id of the entity |
| `name` | String | A new name |
| `position`, `rotation`, `scale` | As in a transform | Each alone; the other two stay |
| `enabled` | Boolean | Switches the entity off or on |
| `set` | Object | By component name: the fields that are named take these values, the other fields of the component keep those of the source. Fields are set at the first level of the data. Data that is not an object replaces the component whole |
| `add` | Object | By component name: components that the entity gets. One that it has is replaced |
| `remove` | Array of strings | Names of components that the entity does not get |

- Every field but `entity` can be left out. The parts of one entry are applied in the order of the table, and the entries in the order of the list.
- A change in an outer scene wins over a change of the same value in a scene inside it.
- A changed component is read like any other, with the same warnings.
- An entry that names an entity that the source does not have gives one warning (`SpawnProblem::ChangeOfMissingEntity`) and is not applied. A component in `set` or `remove` that the entity does not have gives one warning (`SpawnProblem::ChangeOfMissingComponent`); the rest of the entry is applied.
- The transform of the instance itself is not a change: it is the transform of that entity.
- An entry cannot remove an entity of the source, add a child to one, or change its parent or its tags.

Each of these makes spawning fail, and the world is left as it was:

| Problem | Error |
|---|---|
| A source cannot be read, or is not a valid scene | `SceneError::Instance`, with the id and name of the instance, the path, and the error of the source |
| A scene is inside itself, directly or through other scenes ([REQ-SCENE-021](../requirements/scene/REQ-SCENE-021.md)) | `SceneError::SceneInItself`, with the paths of the chain in order |

The source can also be named by its [identity](../rendering/basics.md#naming-an-asset-by-its-identity). In a game that reads loose files, a path of a source is read against the working directory, and an identity is found under the asset root. Two names with one identity and different paths after `?path=` are read as two sources, with the same entities.

Two paths that differ only in `.`, `..` and the kind of slash are the same scene. A disabled instance is not spawned, and neither are the entities of its source; its source is still read and checked.

### Disabled entities

An entity with `"enabled": false` is not spawned, and neither is any entity below it in the hierarchy, whatever its own `enabled` says ([REQ-SCENE-004](../requirements/scene/REQ-SCENE-004.md)). The `EntityIdMap` has no entry for them. `AmbientLight`, `FogSettings`, `SceneBloom`, `SceneGrade`, `SceneFilm`, `SceneBouncedLight` and `SceneSmoothing` on such an entity are not read.

A game cannot switch such an entity on later; it has to spawn it itself. The editor's viewport leaves out the same entities.

### Tags

Every spawned entity has a `Tags` component with the tags of the scene, in their order ([REQ-SCENE-005](../requirements/scene/REQ-SCENE-005.md)). A system finds entities by tag with a query:

```rust,ignore
fn enemies(query: Query<(Entity, &Tags)>) {
    for (entity, _) in query.iter().filter(|(_, tags)| tags.has("enemy")) {
        // ...
    }
}
```

A tag is compared exactly: `enemy` and `Enemy` are two tags.

## Transform

| Field | Type | Default |
|---|---|---|
| `position` | `[x, y, z]` | `[0, 0, 0]` |
| `rotation` | Quaternion `[x, y, z, w]` | `[0, 0, 0, 1]` |
| `scale` | `[x, y, z]` | `[1, 1, 1]` |

Each field can be left out.

A 2D thing has the same transform ([ADR-0014](../decisions/ADR-0014-2d-games.md), decision 1; [ADR-0112](../decisions/ADR-0112-physics-in-2d-in-scene-files.md)): x and y of `position` place it in the plane and z is its depth, `rotation` turns it about z only, and `scale` has 1 for z. An angle `a` about z is the quaternion `[0, 0, sin(a/2), cos(a/2)]`: 30 degrees is `[0.0, 0.0, 0.258819, 0.965926]`, 90 degrees `[0.0, 0.0, 0.707107, 0.707107]`. The Inspector of the editor shows the rotation as three angles in degrees, of which a 2D thing uses the third. The physics in 2D reads x, y and the angle about z, and keeps z and the scale.

## Components

The spawner finds the type of a component by its name in a `ComponentRegistry` ([REQ-SCENE-006](../requirements/scene/REQ-SCENE-006.md)). It has no list of names of its own.

| Registry | Names |
|---|---|
| `ComponentRegistry::with_builtins()`, of `vibe-scene` | The rendering components of this section |
| `vibe_engine::component_registry()`, which a `Game` uses | Those, and the physics components of [Physics](#physics) |
| `vibe_engine::register_physics_2d`, or `Game::register_physics_2d()`, with the feature `physics-2d` of `vibe-engine` | The components of [Physics in 2D](#physics-in-2d) |
| A game | Its own types, with `Game::register_component::<Health>("Health")` |

A type of a game derives `Serialize` and `Deserialize`. A game whose only dependency is `vibe-engine` takes them from `vibe_engine::advanced::serde`, which is the whole library, and names it with `#[serde(crate = "vibe_engine::advanced::serde")]` on the type, as the demo does in `demo/game/src/components.rs` ([REQ-SCENE-042](../requirements/scene/REQ-SCENE-042.md)).

The spawner uses the registry that is a resource of the world, and the built-in one when the world has none. A program that spawns scenes without `Game` and wants the physics components inserts `vibe_engine::component_registry()` as a resource.

Each of these gives one warning that names the entity and the component, and the rest of the entity is spawned:

| Problem | The component |
|---|---|
| No type is registered under the name | Is left out |
| The type cannot read the data | Is left out |
| The data has a field that the type does not have | Is spawned from its other fields, see [Fields that are not read](#fields-that-are-not-read) |

`SceneSpawner::spawn` writes the warnings to the log. `SceneSpawner::spawn_reporting` returns them as `SpawnWarning` values.

### A field that names an entity

A component can name another entity of its scene with a field of the type `EntityRef` ([REQ-SCENE-022](../requirements/scene/REQ-SCENE-022.md)). No built-in component has one; a game uses it in its own types.

```rust
use vibe_engine::advanced::serde::{Deserialize, Serialize};
use vibe_engine::ecs::component;
use vibe_engine::scene::EntityRef;

#[derive(Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
struct Door {
    switch: EntityRef,
}
component!(Door);
```

```json
"components": { "Door": { "switch": "7c9e6679-7425-40de-944b-e07fc1f90ae7" } }
```

- The field is written as the id of the entity. After the spawn `switch.entity()` is the entity of the world.
- The named entity can be written before or after the one that names it.
- In a source of an instance the id is the id in the source. Each instance gets the entity of that instance. For this, a text in the data of a component that is the id of an entity of the same file is taken as naming that entity.
- A change of an instance sets such a field with an id of the scene that the change is written in.
- An id that no spawned entity of the scene has is data that the type cannot read: one warning, and the component is left out.

### Camera

```json
"Camera": {
  "projection": {
    "Perspective": { "fov": 60.0, "near": 0.1, "far": 1000.0 }
  }
}
```

`fov` is the vertical field of view in degrees; the width of the view follows the shape of the window. All three fields of `Perspective` are required. Without `projection`, the camera is a 60° perspective camera with `near` 0.1 and `far` 1000.

An orthographic camera has the height of its view in world units. The width follows the shape of the window. All three fields are required:

```json
"Camera": {
  "projection": {
    "Orthographic": { "height": 20.0, "near": 0.1, "far": 100.0 }
  }
}
```

A `height` that is zero or negative is drawn as 10, with a warning in the log ([REQ-RND-039](../requirements/rendering/REQ-RND-039.md)).

`near` has to be smaller than `far`, both finite, and with perspective above 0. A camera with other planes, two equal values among them, is drawn with `near` 0.1 and `far` 1000, with a warning in the log ([REQ-RND-001](../requirements/rendering/REQ-RND-001.md)).

`is_active` (default `true`) chooses the camera that the frame is drawn from, and that `FlyCameraPlugin` moves. A camera whose `is_active` is false is never drawn from. With no active camera, the renderer uses a default view from above the origin. When several cameras are active, it uses the same one of them in every frame and writes a warning once (REQ-RND-033). See [Rendering Basics](../rendering/basics.md).

### PixelArtView

```json
"PixelArtView": { "pixels_per_unit": 16.0 }
```

Beside a `Camera` with the projection `Orthographic`, it makes each pixel of the art a whole number of pixels of the screen. `pixels_per_unit` is that of the sprites, and 100 when it is left out. See [Sprites](../rendering/sprites.md#a-camera-that-keeps-it-sharp).

### Mesh

`source` is either a primitive or a model file:

| `source` | Shape |
|---|---|
| `{ "Primitive": "Cube" }` | Cube |
| `{ "Primitive": "Plane" }` | Plane |
| `{ "Primitive": { "Sphere": { "subdivisions": 32 } } }` | Sphere |
| `{ "Primitive": { "Cylinder": { "radius": 0.5, "height": 2.0 } } }` | Cylinder |
| `{ "Primitive": { "Capsule": { "radius": 0.5, "height": 2.0 } } }` | Capsule |
| `{ "Asset": "assets/models/crate.glb" }` | `.gltf` or `.glb` file, read against the [asset root](../rendering/basics.md#where-files-are-read-from) |

Without `source`, the mesh is a cube.

A primitive is only drawn when the entity also has a `Material`. A model file without one uses the materials of the file.

### Material

| Field | Type | Default |
|---|---|---|
| `base_color` | `[r, g, b, a]` | `[1, 1, 1, 1]` |
| `metallic` | Number | `0.0` |
| `roughness` | Number | `0.5` |
| `clearcoat`, `clearcoat_roughness` | Number from 0 to 1 | `0.0` |
| `emissive` | `[r, g, b]` | `[0, 0, 0]` |
| `emissive_intensity` | Number, cd/m² for a white `emissive` | `1.0` |
| `normal_scale` | Number | `1.0` |
| `ao_strength` | Number | `1.0` |
| `alpha_cutoff` | Number | None |
| `hide_repeats` | `true` or `false` | `false` |
| `curvature_widens_highlights` | `true` or `false` | `false` |
| `base_color_texture`, `metallic_roughness_texture`, `normal_texture`, `emissive_texture`, `ao_texture` | Path | None |

Every field can be left out. [Materials](../rendering/materials.md) explains what they do.

The colour field is `base_color`. A field called `color` is not read, and the material stays white.

### Lights

Every field of these three components can be left out. Angles are in radians, unlike the camera's `fov`. `intensity` is in lux for a `DirectionalLight` and in candela for a `PointLight` or a `SpotLight`; `range` and `shadow_distance` are in metres ([Light Units and Exposure](../rendering/light-units.md)).

| Component | Field | Type | Default |
|---|---|---|---|
| `DirectionalLight` | `direction` | `[x, y, z]` | `[0, -1, 0]` |
| | `color` | `[r, g, b]` | `[1, 1, 1]` |
| | `intensity` | Number | `1.0` |
| | `cast_shadows` | Boolean | `false` |
| | `shadow_distance` | Number | `50.0` |
| | `shadow_resolution`, `shadow_bias` | Number | `2048`, `0.002`. No effect yet |
| `PointLight` | `color`, `intensity`, `cast_shadows` | | As above |
| | `range` | Number | `10.0` |
| `SpotLight` | `direction`, `color`, `intensity`, `cast_shadows` | | As above |
| | `range` | Number | `10.0` |
| | `inner_angle`, `outer_angle` | Number | π/8 and π/6 |

A point or spot light shines from the position of its entity. `direction` is relative to the entity, so a directional or spot light turns with its entity and its parents ([REQ-RND-003](../requirements/rendering/REQ-RND-003.md)). See [PBR Pipeline](../rendering/pbr-pipeline.md) and [Shadows](../rendering/shadows.md).

### AmbientLight, AmbientGround, FogSettings, SceneBloom, SceneGrade, SceneFilm, SceneBouncedLight and SceneSmoothing

These eight are not components. `Game`, `SceneRenderer` and `HeadlessRenderer` take the first spawned entity whose entry reads and insert it as a resource for the whole scene. A scene without an entry has what the program itself had set, or the default, and nothing of the scene before it. `SceneSpawner::spawn` alone does not insert them; `vibe_scene::read_setting` reads one entry.

They are read with the rules of a component that the spawner knows ([REQ-RND-032](../requirements/rendering/REQ-RND-032.md)). A field that is left out takes its default, the value in the example below. A field that the setting does not have gives a warning, and the setting is read from its other fields. Data that cannot be read gives a warning, and the entry is left out. The entries of every spawned entity are checked, not only the one that is used. A warning names the entity and the setting; the engine writes it to the log, as it does for components.

```json
"AmbientLight": { "color": [1.0, 1.0, 1.0], "intensity": 0.1 },
"AmbientGround": { "color": [0.2, 0.2, 0.2] },
"FogSettings": {
  "enabled": true,
  "mode": "ExponentialSquared",
  "color": [0.7, 0.8, 0.9],
  "density": 0.01,
  "start": 10.0,
  "end": 100.0,
  "height_falloff": 0.1,
  "base_height": 0.0,
  "clear_distance": 0.0
},
"SceneBloom": { "strength": 20.0, "width": 4.5, "edge": 6.0 },
"SceneGrade": {
  "temperature": 6500.0,
  "tint": 0.0,
  "contrast": 1.0,
  "saturation": 1.0,
  "shadows": [1.0, 1.0, 1.0],
  "midtones": [1.0, 1.0, 1.0],
  "highlights": [1.0, 1.0, 1.0],
  "tone_curve": "AsProject"
},
"SceneFilm": { "grain": 0.0, "grain_size": 1.0, "vignette": 0.0 },
"SceneBouncedLight": { "largest_step": 2.0, "rounds_before_picture": 40 },
"SceneSmoothing": { "keep_thin_things": true }
```

`AmbientGround` is the [colour of the ground](../rendering/ibl.md#the-colour-of-the-ground) for the light of the sky; a scene without the entry has none, and is lit as if the setting did not exist. `mode` is `"Linear"`, `"Exponential"` or `"ExponentialSquared"`. `strength` and `width` are in percent, and work where the project has [bloom](../rendering/post-processing.md#bloom) on. `SceneGrade` is the [colour grading](../rendering/post-processing.md#colour-grading), with the [tone curve of the scene](../rendering/post-processing.md#the-tone-curve-of-a-scene), and `SceneFilm` the [film grain and the vignette](../rendering/post-processing.md#film-grain-and-vignette). `SceneBouncedLight` says [how fast bounced light changes](../rendering/ibl.md#how-fast-bounced-light-changes). `SceneSmoothing` says whether [temporal smoothing keeps thin things calm](../rendering/post-processing.md#anti-aliasing), in place of the project, and works where the project has that smoothing. See [Post-Processing](../rendering/post-processing.md).

### Skybox

```json
"Skybox": { "intensity": 1.0 }
```

`intensity` is required. Without a picture, the sky is that of a clear day lit by the first directional light. With a picture, `"illuminance": 20000.0` scales it to give a horizontal surface that many lux without its sun, which it cuts off ([Light Units and Exposure](../rendering/light-units.md#the-sky)). See [Image-Based Lighting](../rendering/ibl.md).

### CameraExposure

```json
"CameraExposure": { "ev100": 15.0 }
```

On the entity of a camera: the exposure in EV100 when that camera is active. Without it, the light is shown as it is. See [Light Units and Exposure](../rendering/light-units.md#exposure).

### CameraLens

```json
"CameraLens": {
  "focus_distance": 5.0,
  "aperture": 2.8,
  "focus_on": null,
  "pull_seconds": 0.3
}
```

On the entity of a camera: what is sharp, and how soft the rest is. Every field may be left out. `focus_on` is the `id` of an entity. Without the component everything is sharp. See [Depth of field](../rendering/post-processing.md#depth-of-field).

### TextOnScreen

```json
"TextOnScreen": {
  "text": "Score 0",
  "look": {
    "font": "fonts/title.ttf",
    "size": 32.0,
    "color": [1.0, 0.8, 0.2, 1.0],
    "align": "Left",
    "width": null,
    "outline": { "width": 1.5, "color": [0.0, 0.0, 0.0, 1.0] },
    "shadow": null
  },
  "place": "TopRight",
  "offset": [-16.0, 16.0],
  "order": 0,
  "visible": true
}
```

Every field can be left out, except the two of an `outline` or a `shadow` that is there. `place` is `"TopLeft"`, `"Top"`, `"TopRight"`, `"Left"`, `"Center"`, `"Right"`, `"BottomLeft"`, `"Bottom"` or `"BottomRight"`. [Text](../systems/text.md#text-on-the-screen) says what each field means.

### TextInWorld

```json
"TextInWorld": {
  "text": "Harbour",
  "look": { "size": 0.3 },
  "anchor": "Bottom",
  "facing": "Camera",
  "units": "World",
  "light": { "Own": 1.0 },
  "hidden_by_objects": true,
  "visible": true
}
```

Every field can be left out. `look` has the fields that it has in `TextOnScreen`, and its size is 20 when it is left out. `anchor` takes the same names as `place` there. `facing` is `"Entity"` or `"Camera"`, `units` is `"World"` or `"Screen"`, and `light` is `"Scene"` or `{ "Own": strength }`. [Text](../systems/text.md#text-in-the-world) says what each field means.

### Sprite

```json
"Sprite": {
  "picture": "sprites/hero.png",
  "rect": { "x": 32, "y": 0, "width": 16, "height": 24 },
  "pixels_per_unit": 16.0,
  "anchor": [0.5, 1.0],
  "color": [1.0, 1.0, 1.0, 1.0],
  "mirror_x": false,
  "mirror_y": false,
  "visible": true
}
```

Every field can be left out, except the four of a `rect` that is there. Without `rect`, or with `null`, the whole picture is shown. [Sprites](../rendering/sprites.md) says what each field means.

### SpriteAnimation

```json
"SpriteAnimation": {
  "sheet": "sprites/hero.vsheet",
  "list": "walk",
  "looped": true,
  "speed": 1.0,
  "paused": false
}
```

The list of frames that the `Sprite` of the entity plays. Every field can be left out. The frame that is shown is not part of a scene. [Sheets and Frame Lists](../rendering/sheets.md) says what each field means, and how a sheet is written.

### TileLayer

```json
"TileLayer": {
  "map": "levels/meadow.vtiles",
  "sheet": "sprites/meadow.vsheet",
  "tile_size": [1.0, 1.0],
  "color": [1.0, 1.0, 1.0, 1.0],
  "visible": true
}
```

A layer of a tile map, with its upper left corner at the entity. Every field can be left out. The tiles that a game changes while it runs are not part of a scene. [Tile Maps](../rendering/tile-maps.md) says what each field means, and how the file of the tiles is written.

### Physics

With the registry of the engine, a scene gives an entity the components of `vibe-physics` ([REQ-SCENE-003](../requirements/scene/REQ-SCENE-003.md)):

```json
"RigidBody": "Dynamic",
"Collider": {
  "shape": { "Box": { "half_extents": [0.5, 0.5, 0.5] } },
  "friction": 0.9
}
```

| Component | Data |
|---|---|
| `RigidBody` | `"Dynamic"`, `"Static"`, `"KinematicPositionBased"` or `"KinematicVelocityBased"` |
| `Collider` | `shape`, and optionally `sensor`, `friction`, `restitution`, `density`, `impact_events` and `impact_threshold` (N·s). A field that is left out takes the default of `vibe_physics::Collider` |
| `CharacterController` | Optionally `max_step_height`, `max_slope_degrees`, `snap_to_ground`, `skin`, `jump_height`, `gravity_scale` and `mass`. A field that is left out takes the default of `vibe_physics::CharacterController` ([Characters](../systems/physics.md#characters), [REQ-PHYS-024](../requirements/physics/REQ-PHYS-024.md)) |
| `Velocity` | Optionally `linear` and `angular`, three numbers each: the velocity that the body starts with |
| `GravityScale` | A number that multiplies gravity for the body: `"GravityScale": 0.5` |
| `Damping` | Optionally `linear` and `angular` |
| `LockedAxes` | Optionally `translation_x`, `translation_y`, `translation_z`, `rotation_x`, `rotation_y` and `rotation_z`, each `true` or `false` |
| `Ccd` | `"Disabled"` or `"Enabled"` |
| `CollisionGroups` | Optionally `memberships` and `filters`, masks of 32 bits written as numbers ([Collision groups](../systems/physics.md#collision-groups)) |
| `ExternalForce` | Optionally `force` and `torque`, three numbers each: a push in every step |

For the last seven, a field that is left out takes the default of the `vibe-physics` type of the same name ([REQ-SCENE-043](../requirements/scene/REQ-SCENE-043.md)). `ExternalImpulse` is not in a scene: it acts in one step only, and a body that starts moving has a `Velocity`.

| Shape | Data |
|---|---|
| `Box` | `half_extents`: three numbers |
| `Sphere` | `radius` |
| `Capsule`, `Cylinder`, `Cone` | `half_height`, `radius`, along the Y axis |
| `ModelTriMesh`, `ModelConvexHull` | `model`: the path of a model file, or `null` for the model that the `Mesh` of the entity draws. `mesh`: the place of a mesh in the file from 0, its name, or `null` for every mesh that the model places. A field that is left out is `null` |

A floor whose collider is the triangles of the model that it draws, and a rock whose collider is the convex hull of one mesh of another file ([Colliders from models](../systems/physics.md#colliders-from-models)):

```json
"Mesh": { "source": { "Asset": "models/floor.glb" } },
"RigidBody": "Static",
"Collider": { "shape": { "ModelTriMesh": {} } }
```

```json
"Collider": { "shape": { "ModelConvexHull": { "model": "models/rocks.glb", "mesh": "Rock" } } }
```

The scene builder writes the same shape with `rigid_body`, `collider_box`, `collider_sphere`, `collider_capsule` and `collider_cylinder`. It has no function for a shape made from a model.

`PhysicsPlugin`, which is part of `DefaultPlugins`, creates the body and the collider from these components and moves the body ([Physics](../systems/physics.md), [REQ-PHYS-001](../requirements/physics/REQ-PHYS-001.md)).

### Physics in 2D

A game with the feature `physics-2d` of `vibe-engine` that calls `Game::register_physics_2d()` reads the components of `vibe-physics-2d` from its scenes ([Physics in 2D](../systems/physics.md#physics-in-2d), [REQ-PHYS-007](../requirements/physics/REQ-PHYS-007.md)). Their types have the names of the 3D types, so a scene names each with `2d` at the end, and one scene can have both ([ADR-0112](../decisions/ADR-0112-physics-in-2d-in-scene-files.md)):

```json
"RigidBody2d": "Dynamic",
"Collider2d": {
  "shape": { "Box": { "half_extents": [0.3125, 0.4375] } },
  "friction": 0.0
},
"LockedAxes2d": { "rotation": true }
```

| Component | Data |
|---|---|
| `RigidBody2d` | As `RigidBody` |
| `Collider2d` | `shape`, and optionally `sensor`, `friction`, `restitution`, `density`, `impact_events` and `impact_threshold`, as `Collider` |
| `CharacterController2d` | As `CharacterController`, in the units of the game ([A character in 2D](../systems/physics.md#a-character-in-2d)) |
| `Velocity2d` | Optionally `linear`, two numbers, and `angular`, one number in radians a second about z |
| `GravityScale2d` | A number, as `GravityScale` |
| `Damping2d` | As `Damping` |
| `LockedAxes2d` | Optionally `translation_x`, `translation_y` and `rotation`, each `true` or `false` |
| `Ccd2d` | As `Ccd` |
| `CollisionGroups2d` | As `CollisionGroups` |
| `ExternalForce2d` | Optionally `force`, two numbers, and `torque`, one number |
| `OneWay` | Optionally `normal`, two numbers, default `[0, 1]`: the collider of the entity is solid only from that side ([One-way colliders](../systems/physics.md#one-way-colliders)) |
| `PassOneWay` | `{}`: no `OneWay` collider holds the body or the character of the entity |
| `TileColliders` | Optionally `friction`, and `one_way` (`true` for platforms solid from above only): the [tile layer](#tilelayer) of the entity is solid ([Colliders from tile maps](../systems/physics.md#colliders-from-tile-maps)) |

A field that is left out takes the default of the `vibe-physics-2d` type, or of `TileColliders`. `OneWay`, `PassOneWay` and `TileColliders` have no 3D form, so their names have no `2d` ([ADR-0116](../decisions/ADR-0116-the-2d-character-and-one-way-colliders-in-scenes-and-the-editor.md)). `ExternalImpulse2d` is not in a scene, as `ExternalImpulse` is not; nor are `CharacterMotion` and `CharacterState`, which the game sets and reads while it runs.

| Shape | Data |
|---|---|
| `Box` | `half_extents`: two numbers |
| `Circle` | `radius` |
| `Capsule` | `half_height`, `radius`, along the Y axis |
| `ConvexPolygon` | `points`: a list of points of two numbers |
| `Segment` | `a`, `b`: two points |
| `Segments` | `segments`: a list of pairs of points, `[[[0, 0], [4, 0]], [[4, 0], [4, 2]]]` |
| `Triangle` | `a`, `b`, `c` |

The layers of the ground and of the planks of `examples/platformer/assets/level.vscene`:

```json
"TileLayer": { "map": "level/ground.vtiles", "sheet": "sprites/tiles.vsheet" },
"TileColliders": { "friction": 0.0 }
```

```json
"TileLayer": { "map": "level/planks.vtiles", "sheet": "sprites/tiles.vsheet" },
"TileColliders": { "friction": 0.0, "one_way": true }
```

A game that did not register them gets a warning for each of these names, as for any name that is not registered, and a 3D game's registry stays without them. A program that spawns scenes without `Game` calls `vibe_engine::register_physics_2d` on its registry.

## Fields that are not read

When a registered component has a field that its type does not have, the component is created from its other fields, and the spawner writes a warning to the log that names the entity, the component and the field:

```text
Scene 'Level': entity 'Crate': the component Material has no field 'color'; it is not read
```

This is usually a typing error, or a name from an older shape of the format. The fields of a component whose name is not registered are not checked ([REQ-SCENE-014](../requirements/scene/REQ-SCENE-014.md)). The fields of `AmbientLight`, `FogSettings`, `SceneBloom`, `SceneGrade`, `SceneFilm`, `SceneBouncedLight` and `SceneSmoothing` are checked by the same rules when the settings are read ([REQ-RND-032](../requirements/rendering/REQ-RND-032.md)), as [AmbientLight, FogSettings, SceneBloom, SceneGrade, SceneFilm, SceneBouncedLight and SceneSmoothing](#ambientlight-ambientground-fogsettings-scenebloom-scenegrade-scenefilm-scenebouncedlight-and-scenesmoothing) describes.

## Scenes from the editor

The editor reads and writes the same file. What it adds is in the shape that the spawner reads: Create > Cube, Plane and Sphere write the `Mesh` and `Material` of the scene builder, and a model dragged into the scene gets `"Mesh": { "source": { "Asset": "asset://guid/<GUID>?path=<path from the project folder>" } }` and no `Material`. The editor's viewport draws the file as a game does.

Scenes saved by the editor before that are in another shape:

| In the file | In a game |
|---|---|
| `"Material": { "color": [...] }` | White material, because the field is `base_color` |
| `"Mesh": { "path": "..." }`, for a model dragged into the scene | A cube, because the field is `source` |

Spawning such a scene gives a warning for each of these fields.

`assets/scenes/test.vscene` is a scene with parents and children, for trying the editor by hand.

## Reading and writing in code

```rust,no_run
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneError;

fn main() -> Result<(), SceneError> {
    let mut scene = SceneDocument::load("examples/game-from-scene/assets/main.vscene")?;
    scene.spawn_sphere().position(0.0, 2.0, 0.0).build();
    scene.save("copy.vscene")?;

    let mut world = World::new();
    let level = SceneSpawner::spawn(&mut world, &scene)?;
    if let Some(camera) = scene.find_entity_by_name("MainCamera") {
        let entity = world.resource::<EntityIdMap>().get_entity(camera.id);
        println!("camera entity: {entity:?}");
    }
    SceneSpawner::despawn(&mut world, level)?;
    Ok(())
}
```

| Function | Purpose |
|---|---|
| `SceneDocument::load(path)`, `save(path)` | Read or write a file |
| `SceneDocument::from_json(text)` | Read a string |
| `to_json()`, `to_json_compact()` | Write a string, indented or on one line |
| `SceneSpawner::spawn(&mut world, &scene)` | Create the entities. Returns the `SceneHandle` of the spawn |
| `SceneSpawner::spawn_reporting(&mut world, &scene)` | The same, and returns the fields that were not read as `SpawnWarning` values |
| `SceneSpawner::spawn_instance(&mut world, &scene, instance, transform)` | Create the entities with ids derived from the instance id, placed by the transform. Returns the `SceneHandle` |
| `SceneSpawner::spawn_new_instance(&mut world, &scene, transform)` | The same, with a new instance id each time |
| `SceneSpawner::entities(&world, handle)` | The entities of a spawn that are alive |
| `SceneSpawner::despawn(&mut world, handle)` | Remove the entities of a spawn, and no others |

A world can hold several scenes ([REQ-SCENE-023](../requirements/scene/REQ-SCENE-023.md)):

- Each spawn has a handle. Every entity of the spawn carries it in the component `InScene`. An entity that a game makes in code has no `InScene`.
- The resource `EntityIdMap` of the world has the entity of each id, for all scenes.
- A scene with an id that an entity of the world has already is refused with `SceneError::IdInWorld`, and nothing is spawned. So the same scene cannot be in a world two times as it is. `spawn_instance` puts it in any number of times, each time with another instance id ([REQ-SCENE-024](../requirements/scene/REQ-SCENE-024.md)): the id of each entity is derived from the instance id and its id in the scene, by the rule for an instance in a file. No entity is made for the instance; an entity without a parent is placed by the transform.
- `despawn` removes the entities of the spawn that are alive, and their entries of the map. An entity of another scene or one made in code that is a child of a removed entity stays, without a parent.
- A handle whose spawn was removed gives `SceneError::NotSpawned`.

The spawner gives each entity `EntityId`, `Name`, `Transform` (and with it `GlobalTransform`), `ParentId`, `ChildrenIds` and `Tags`, plus the components above. An entity with a parent also gets `Parent`, and the parent gets `Children`. `ChildrenIds` holds the ids of the spawned children in the order of the file, as `Children` holds their entities ([REQ-SCENE-007](../requirements/scene/REQ-SCENE-007.md)).

Nothing writes a scene from a running world: there is no function that turns ECS entities back into a `SceneDocument`.


### Local collider pose

A 3D `Collider` may include `local_position` (three numbers in metres) and `local_rotation_degrees` (three XYZ angles in degrees). Each omitted field means three zeros. These fields place the shape relative to its entity, after scaling its dimensions by absolute world scale and its displacement by signed world scale. The entity's transform remains the body's pivot. For example, a box 0.34 m high centred 0.17 m above its pivot has `"local_position": [0, 0.17, 0]` ([REQ-PHYS-034](../requirements/physics/REQ-PHYS-034.md)).
