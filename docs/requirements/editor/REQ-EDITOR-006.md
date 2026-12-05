# REQ-EDITOR-006: The Hierarchy lists the entities of the active scene as a tree

| Field | Value |
|---|---|
| ID | REQ-EDITOR-006 |
| Area | Editor |
| Priority | High |
| Status | Verified |
| Source | Issue #68; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Hierarchy pane SHALL list every entity of the active scene by name, with children under their parent, and SHALL show the scene as it is after every change.

## Rationale

The Hierarchy is the only place where the user sees which entities a scene has and how they are nested. In the old interface the tree is rebuilt by explicit calls after each operation, and an operation that forgets the call leaves it stale.

## Acceptance criteria

1. Root entities are listed in the order of the scene; the children of an entity follow it, indented.
2. An entity with children has an arrow that hides and shows them; an entity without children has none.
3. A change of the scene from anywhere (a menu, an undo, another pane) is shown in the next frame.
4. With no scene open the pane says "No scene is open".
5. The picture of the tree matches a stored snapshot.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/main.rs`, named `req_editor_006_*`. The snapshot is `tests/snapshots/hierarchy_tree.png`.

## Notes

Which entities are collapsed is kept for the run of the editor and is not saved.
