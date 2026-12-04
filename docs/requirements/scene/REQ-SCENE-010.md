# REQ-SCENE-010: A model added in the editor is stored as a Mesh whose source names the file

| Field | Value |
|---|---|
| ID | REQ-SCENE-010 |
| Area | Scene |
| Priority | Critical |
| Status | Proposed |
| Source | Issue #46; `create_mesh_entity` in `crates/vibe-editor/src/commands/asset.rs` |
| Crates | `vibe-editor` |

## Requirement

When the editor adds an entity for a model file, it SHALL give the entity a `Mesh` component of the form `{"source": {"Asset": "<path>"}}`, which is the form that `SceneSpawner` reads into `vibe_renderer::Mesh`.

## Rationale

`create_mesh_entity` writes `"Mesh": {"path": "<path>"}`. The engine's `Mesh` (`crates/vibe-renderer/src/mesh.rs`) has no field `path`. The struct has `#[serde(default)]` and does not reject unknown fields, so `SceneSpawner::spawn_components` reads the component without an error, drops `path`, and takes the default `source`, which is `MeshSource::Primitive(PrimitiveType::Cube)`. A game therefore shows a cube where the scene has a model, and no message says so.

The scene builder (`mesh_asset` in `crates/vibe-scene/src/builder.rs`) and `docs/architecture/scene-format.md` already use the `source` form. The editor is the only writer of the `path` form.

## Acceptance criteria

1. After `EditorSession::add_model` for a model file, the entity's `Mesh` component has the field `source` and no field `path`.
2. The scene is saved by the session to a file, loaded with `SceneDocument::load` and spawned with `SceneSpawner::spawn`. The spawned entity has a `vibe_renderer::Mesh` whose `source` is `MeshSource::Asset` with the path of REQ-SCENE-011.
3. Undo removes the entity, as before (REQ-EDITOR-030).

## Verification

To be written: `req_scene_010_a_dropped_model_spawns_as_an_asset_mesh` in `crates/vibe-editor/tests/scene_format.rs`. It drives an `EditorSession` without a window, on a project in a temporary directory, saves the scene, and spawns the file into a `World`. `vibe-editor` already depends on `vibe-scene` and `vibe-renderer`.

## Notes

The path inside `Asset` is stated by REQ-SCENE-011. Whether the entity also gets a `Material` is stated by REQ-SCENE-012.

Alternative considered: the engine accepts `path` as a second name for `source`. Rejected: the format would have two shapes for one thing, and `path` holds a plain string while `source` holds a primitive or a file.

Scene files that were saved with the `path` form are not converted by this requirement. REQ-SCENE-014 makes the spawner report them.

The editor's viewport does not load the model; it draws every entity as a cube. That is outside this requirement (issue #125).
