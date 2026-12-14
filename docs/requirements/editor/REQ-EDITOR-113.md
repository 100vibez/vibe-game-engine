# REQ-EDITOR-113: An entity is hidden in the viewport from the Hierarchy

| Field | Value |
|---|---|
| ID | REQ-EDITOR-113 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #665; `docs/editor/design.md`, "Hierarchy" |
| Crates | `vibe-editor` |

## Requirement

The eye of a row of the Hierarchy SHALL hide the entity, with everything under it, in the editor's viewport, and show it again, without changing the scene.

## Rationale

To work on what is behind or inside something, the user has to get it out of the way; disabling it changes the game and the scene file ([ADR-0053](../../decisions/ADR-0053-hidden-and-locked-in-the-viewport.md); design page, "Hierarchy").

## Acceptance criteria

1. The eye is shown on a row under the pointer and on a selected row, and always on a row whose entity or an ancestor of it is hidden; the icon is `eye` for a shown entity and `eye-closed` for a hidden one, fainter when only an ancestor is hidden. Its accessible name is "Hide" or "Show" and the entity's name.
2. A click on the eye of a selected row hides or shows every selected entity; on another row, that entity only.
3. A hidden entity, and what is under it, is not drawn in the viewport, has no marker there and cannot be selected by a click there. The Hierarchy still selects it.
4. Hiding adds no step of undo, does not mark the scene as changed and is not written to the scene file. It lasts while the scene is open.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/flags.rs` and `crates/vibe-editor/tests/viewport_tools/hierarchy.rs`, named `req_editor_113_*`.
