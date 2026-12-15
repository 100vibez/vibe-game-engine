# REQ-EDITOR-266: Redo of a step that created entities brings back the same entities, with the same ids

| Field | Value |
|---|---|
| ID | REQ-EDITOR-266 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #964, found in #921 (PR #962) |
| Crates | `vibe-editor` |

## Requirement

An undo step that creates entities SHALL keep the ids that it gave them the first time it was carried out, and Redo of that step SHALL add exactly those entities again, with those ids.

## Rationale

Redo of Create Empty, of a Create menu shape or of a model dropped into the scene built a new entity with a new id each time. The steps after it in the redo history name the entity by its id, so after Undo twice and Redo twice a changed value acted on nothing; and a game playing in the Viewport saw a remove of one id and an add of another (REQ-EDITOR-264).

## Acceptance criteria

1. Create Empty, a shape of the Create menus and a model dropped into the scene give, after Undo and Redo, an entity with the id that the first time gave it.
2. After a creation and a change of a value of the new entity, Undo twice and Redo twice give the entity with that id and the changed value.
3. Paste and Duplicate add, after Undo and Redo, the entities with the ids of the first time (REQ-EDITOR-265).
4. While Play shows the game in the Viewport, the change that Redo carries out again after Redo of the creation reaches the game for the same id.

## Verification

`req_editor_266_*`: in `crates/vibe-editor/tests/session/redo_ids.rs` for criteria 1 to 3 through the session, and in `crates/vibe-editor/src/commands/asset.rs` for the command of a dropped model; criterion 4 in `crates/vibe-editor/tests/play_game/live_edits.rs`, with the game that writes the edits it gets.

## Notes

Redo carries a step out again with `Command::execute`: the commands that create entities keep those they made the first time and add them again. Paste and Duplicate kept their ids already, since the copies are made before the step. Where the game also gets the entities that a change adds (REQ-EDITOR-264), Redo of a creation sends the add of the same id.
