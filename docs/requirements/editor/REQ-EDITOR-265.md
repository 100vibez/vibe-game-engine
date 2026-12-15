# REQ-EDITOR-265: Copy, Paste and Duplicate take an entity with everything under it and place only the copied roots

| Field | Value |
|---|---|
| ID | REQ-EDITOR-265 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #963, found in #921 (PR #962) |
| Crates | `vibe-editor` |

## Requirement

Copy and Duplicate SHALL take each selected entity with every entity under it, and Paste and Duplicate SHALL add the copies as one undo step, each copied root at the place of its original and every other copy with its transform relative to its parent unchanged.

## Rationale

Copy took only the selected entities, so duplicating a lamp gave an entity without its model, flame and light unless those were selected too; and Paste moved every copy, children included, by one metre in x and z relative to its parent, so the parts of a copied lamp drifted apart from it. A copied object has to keep its shape.

Where a pasted copy goes is a choice between two ways that shipped editors take: the copy at the place of its original, selected so that the gizmo moves it from there; or the copy moved by a fixed offset. A fixed offset has no size that suits a cup and a house, and it lifts a copy off the floor or the table it stood on, so the user moves it again anyway. The copy stays in place, selected; the Hierarchy and the outline of the selection show that it is there.

## Acceptance criteria

1. Copy of a selected entity puts it on the clipboard with every entity under it, to any depth, a parent before its children.
2. An entity that is selected together with one of its ancestors is copied once, with that ancestor.
3. The copies get new ids. A copy under a copied entity is under the copy of that entity, keeps its name, its transform, its components and its tags.
4. A copied root gets the suffix " (Copy)" and the parent of its original when the scene that it is pasted into has that parent; then it keeps its transform. Otherwise it becomes a root with the world transform that its original had.
5. An instance of another scene is copied as an instance of the same scene with the same changes; the entities that it puts in come from its source, under the copy, with ids derived from the copy's id (REQ-SCENE-019).
6. Paste and Duplicate select the copied roots only.
7. One Undo removes every entity that a Paste or a Duplicate added; Redo adds them again with the same ids.

## Verification

`req_editor_265_*` in `crates/vibe-editor/tests/session/copy_subtree.rs`: a table lamp under a moved, turned and scaled group is duplicated (criteria 1, 3, 4, 6), pasted into a new scene and compared in world space (criteria 4, 6), copied with its light also selected (criterion 2), undone and redone (criterion 7), and an instance with a change is duplicated and put in from its source (criterion 5). The whole is judged with a screenshot of the editor after a lamp of the demo's room is duplicated.

## Notes

The copies are added after the last entity of the scene, so a copied root is the last child of its parent in the Hierarchy. Duplicate copies and then pastes, so it replaces the content of the clipboard (REQ-EDITOR-010).
