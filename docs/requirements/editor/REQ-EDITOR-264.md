# REQ-EDITOR-264: During Play in the Viewport, entities added, removed, enabled and disabled reach the game

| Field | Value |
|---|---|
| ID | REQ-EDITOR-264 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #921; ADR-0115, step 2; ADR-0120 |
| Crates | `vibe-editor` |

## Requirement

While Play shows the game in the Viewport, the editor SHALL send the game, after each undo step, Undo and Redo, the entities that the change added, with their data and those that their instances put in, and the ids of the entities that it removed, enabling and disabling among them, compared with the instances of the scene put in from the project's files.

## Rationale

Step 1 of ADR-0115 (REQ-EDITOR-261) sent the values that changed, and said in a warning that entities added, removed, enabled or disabled reach the game only at the next Play, after a build. Creating, duplicating, pasting, deleting, dropping a model and the checkbox of an entity are among the most common changes of a scene.

## Acceptance criteria

1. Create Empty during Play sends an edit whose `added` is the new entity with its data; no warning speaks of the next Play.
2. Deleting an entity sends its id and the ids of its children in `removed`.
3. Disabling an entity sends its id and those of its children in `removed`; enabling it sends them in `added`, the parent first, with their data.
4. Undo of an add sends its id in `removed`, and Redo sends the entity in `added` again.
5. Duplicating an instance of another scene file sends the copy and the entities that it puts in, by their derived ids, the copy's parts under it, without the field `instance`.
6. With the game in a window of its own nothing is sent, as REQ-EDITOR-261 says.

## Verification

`req_editor_264_*` in `crates/vibe-editor/tests/play_game/live_entities.rs`, with a game that writes the edits it gets; criterion 6 is `req_editor_261_with_the_game_in_its_own_window_the_scene_is_locked`. The game's side is REQ-CORE-022. The whole is judged with screenshots of the editor playing the demo: a crate added, a lamp duplicated, a plant deleted and a barrel disabled.

## Notes

When the scene of an instance cannot be read, the scenes are compared without the instances put in, and an added instance reaches the game without its entities; the Viewport says that the scene cannot be read.
