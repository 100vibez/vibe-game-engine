# REQ-EDITOR-075: A field that names another entity is chosen from the entities of the scene

| Field | Value |
|---|---|
| ID | REQ-EDITOR-075 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #573; ADR-0027 |
| Crates | `vibe-editor` |

## Requirement

For a field that a described type gives the kind `Entity`, the Inspector SHALL show a list of the entities of the scene by name, and store the id of the entity chosen, or `null` for none, so that a game gets that entity in the field's `EntityRef`.

## Rationale

The links between the parts of a level are `EntityRef` fields: a plate names the door that it opens (`devlog/roadmap/demo-game.md`). A scene stores such a field as the id of the entity (REQ-SCENE-022), which the Inspector showed as a text to type. Nobody types an id.

## Acceptance criteria

1. The list has `None` first, then each entity of the scene by its name, in the order of the scene. It shows the name of the entity that the field names, or `None` for `null`.
2. A click on an entity stores its id in the field. A game that spawns the scene gets that entity in the `EntityRef` and reports no problem.
3. A click on `None` stores `null`; an `Option<EntityRef>` is then `None` in a game.
4. An id that no entity of the scene has is shown as `Missing` and the id.
5. After a rename of the entity, the list shows the new name; the id stays.
6. Each choice is one undo step.

## Verification

Tests in `crates/vibe-editor/tests/game_components/entities.rs`, named `req_editor_075_*`, with `egui_kittest`, the field `opened_by` of the type `Door` of the test, and `SceneSpawner::spawn_reporting` for criterion 2.

## Notes

Two entities of one name are both listed, and cannot be told apart. An entity of an instance (REQ-SCENE-018) is not in the scene file, and is not listed. A list of entities is not a kind yet.
