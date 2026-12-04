# REQ-SCENE-012: The editor adds no Material to a model it adds to a scene

| Field | Value |
|---|---|
| ID | REQ-SCENE-012 |
| Area | Scene |
| Priority | High |
| Status | Proposed |
| Source | Issue #46 and its comment; `docs/decisions/ADR-0003-model-materials.md`; `create_mesh_entity` in `crates/vibe-editor/src/commands/asset.rs` |
| Crates | `vibe-editor` |

## Requirement

When the editor adds an entity for a model file, it SHALL NOT give the entity a `Material` component.

## Rationale

`create_mesh_entity` adds `"Material": {"color": [0.2, 0.6, 0.8, 1.0]}` to every model, as a placeholder that makes the editor's viewport draw the entity blue.

ADR-0003 decided that an entity with a model and no `Material` is drawn with the materials of the file, and that an entity with a `Material` is drawn with that one material on all parts (REQ-RND-009, status `Verified`). The decision names this placeholder as something that has to go.

The placeholder is wrong twice in a game. It is a `Material`, so the materials of the file are not used. Its only field is `color`, which the engine's `Material` does not read (`#[serde(skip_deserializing)]` on `color` in `crates/vibe-renderer/src/material.rs`), so the material that replaces them is the default one: white.

## Acceptance criteria

1. After `EditorSession::add_model` for a model file, the entity has a `Mesh` component and no `Material` component.
2. The scene is saved by the session, loaded with `SceneDocument::load` and spawned with `SceneSpawner::spawn`. The spawned entity has a `vibe_renderer::Mesh` and no `vibe_renderer::Material`.
3. A `Material` that an entity with a model already has in a scene file is kept when the editor opens and saves the scene.

## Verification

To be written: `req_scene_012_a_dropped_model_has_no_material` and `req_scene_012_a_material_in_the_file_is_kept` in `crates/vibe-editor/tests/scene_format.rs`, with an `EditorSession` without a window and a `World` for the spawned scene.

## Notes

Depends on REQ-SCENE-010.

Without the placeholder, the editor's viewport draws the entity in its default colour, grey, and no longer blue (`EntityRenderer::prepare` in `crates/vibe-editor/src/entity_renderer.rs`). A way to tell models from other entities in the viewport, if one is wanted, has to come from the `Mesh` component and not from data written to the scene.

Alternative considered: keep a `Material`, written with `base_color`. Rejected because of ADR-0003: it would hide the materials of the file in every scene made with the editor.

How the engine draws the model is stated by REQ-RND-009 to REQ-RND-012 and is not part of this requirement.
