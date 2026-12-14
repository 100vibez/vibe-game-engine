# REQ-EDITOR-114: An entity is locked against selection in the viewport from the Hierarchy

| Field | Value |
|---|---|
| ID | REQ-EDITOR-114 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #665; `docs/editor/design.md`, "Hierarchy" |
| Crates | `vibe-editor` |

## Requirement

The lock of a row of the Hierarchy SHALL keep a click in the editor's viewport from selecting the entity, or anything under it, and release it again, without changing the scene.

## Rationale

A floor or a wall under the pointer is selected by a click meant for what stands on it ([ADR-0053](../../decisions/ADR-0053-hidden-and-locked-in-the-viewport.md); design page, "Hierarchy").

## Acceptance criteria

1. The lock is shown as the eye is (REQ-EDITOR-113, criterion 1), with the icons `lock-simple-open` and `lock-simple`; its accessible name is "Lock" or "Unlock" and the entity's name.
2. A click on the lock of a selected row locks or unlocks every selected entity; on another row, that entity only.
3. A click in the viewport does not select a locked entity, or one under it, and selects what is behind it instead. The Hierarchy still selects it, and the gizmo still moves it.
4. Locking adds no step of undo, does not mark the scene as changed and is not written to the scene file.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/flags.rs` and `crates/vibe-editor/tests/viewport_tools/hierarchy.rs`, named `req_editor_114_*`.
