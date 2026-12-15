# REQ-EDITOR-261: During Play in the Viewport the scene can be changed, and each change reaches the game

| Field | Value |
|---|---|
| ID | REQ-EDITOR-261 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #920; ADR-0115, step 1, option 4.1; ADR-0120 |
| Crates | `vibe-editor` |

## Requirement

While Play shows the game in the Viewport, the editor SHALL let the scene be changed as while editing, and SHALL send the game, after each undo step, Undo and Redo, the changes of the scene compared entity by entity, and during a gizmo drag the transforms of the dragged entities at each frame of the drag; with the game in a window of its own, or without a game, the scene SHALL stay locked and the editor SHALL say why.

## Rationale

Play kept a copy of the scene and refused every change until Stop (REQ-EDITOR-045), so tuning a light or placing an object meant Stop, a change, and Play again, with a build. ADR-0115 makes the running game a view of the scene being edited.

## Acceptance criteria

1. While the game plays in the Viewport, `EditorSession::scene_editable` and `EditorSession::edits_reach_game` are true; the Inspector's fields, Undo, Redo, Paste, Duplicate, Delete and Create Empty are enabled; the scene tabs stay disabled (REQ-EDITOR-036).
2. A change of a value is sent as an `Edit` with that value only; Undo sends the reverse and Redo the change again.
3. A gizmo drag sends the transform of each frame; its end, which records one undo step, sends nothing more.
4. A change made before the game started, while it was built, is in the scene that the game starts with; one made before the game said hello is sent after the hello.
5. Entities added, removed, enabled or disabled stay in the scene, are not sent, and a warning says that the game shows them from the next Play.
6. With "Play in a Window" a change is refused, with a warning that says that changes reach only a game in the Viewport.
7. The tab of the frame of play mode says "Playing · Edits reach the game" while the game plays in the Viewport, and its tooltip says what Stop does with the changes.

## Verification

`req_editor_261_*` in `crates/vibe-editor/tests/play_game/live_edits.rs`, with a game that writes the edits it gets; the game's side is REQ-CORE-021. Criterion 7 and the whole is judged with screenshots of the editor playing the demo.

## Notes

The gizmo is not drawn over the game in the Viewport (REQ-EDITOR-250, criterion 3); during Play an entity is moved with the fields of the Inspector, whose drag is sent at each frame too.
