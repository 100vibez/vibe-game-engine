# REQ-EDITOR-115: A row dropped between two rows of the Hierarchy goes there

| Field | Value |
|---|---|
| ID | REQ-EDITOR-115 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #665; `docs/editor/design.md`, "Hierarchy" |
| Crates | `vibe-editor` |

## Requirement

Dropping rows of the Hierarchy between two rows SHALL put their entities at that place in the tree, under the parent of that place, and each move SHALL be undoable.

## Rationale

The order of the children of an entity could not be changed by dragging (REQ-EDITOR-009, notes), and a drag showed only a frame on the row under the pointer, not where a drop would go (issue #665).

## Acceptance criteria

1. The top quarter of a row puts the entities before it, under its parent; the bottom quarter puts them after it, or first under it when its children are shown; the middle makes it their parent (REQ-EDITOR-009).
2. While dragging, a line of `accent` shows a drop between rows, at the indent of the place, and a frame shows a drop on a row. A place under a dragged entity shows nothing and refuses the drop.
3. Several entities keep their order. An entity that is already at that place is not moved and adds no step of undo.
4. A drop under the rows makes the entities the last roots.
5. One undo takes back the move of one entity, its parent and its place.
6. A drag near the top or the bottom of the rows scrolls them.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/order.rs`, named `req_editor_115_*`.
