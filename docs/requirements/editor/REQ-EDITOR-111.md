# REQ-EDITOR-111: The rows of the Hierarchy show every state of a row

| Field | Value |
|---|---|
| ID | REQ-EDITOR-111 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #665; issue #855 (second review, item 2); `docs/editor/design.md`, "Hierarchy" |
| Crates | `vibe-editor` |

## Requirement

Each row of the Hierarchy SHALL be 24 points high over the full width of the pane and SHALL show whether it is under the pointer, selected, and selected while the pane does not have the focus.

## Rationale

The rows were egui's selectable labels as wide as their text, with no stripe and one look of the selection, so a long list was hard to follow and the selection looked the same whether the keyboard acted on the Hierarchy or not (tracker #661; design page, "Hierarchy" and "Every state is visible").

## Acceptance criteria

1. Rows are 24 points high and as wide as the pane; every second row has the stripe `bg.stripe`.
2. A row under the pointer is `bg.hover`.
3. A selected row is `selection` with a bar of 2 points of `accent` at its left while the pane has the focus, and `selection.inactive` with a bar of `line.strong` while it does not. The pane has the focus from a click in it until a click elsewhere.
4. A child is indented by 14 points a level; its depth is given to assistive technology as the level of the row.
5. When another pane selects an entity, the Hierarchy expands its ancestors and, when its row is not in view with a row of room above and below it, scrolls the row to the middle of the pane, so that the rows around it show. A row chosen with the keyboard scrolls into view with a row of room on the side it moves to.
6. Only the rows in view are laid out, so that the cost of a frame does not grow with the size of the scene.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/rows.rs`, named `req_editor_111_*` (criteria 4 and 5), and the snapshot `tests/snapshots/hierarchy_states.png` (criteria 1 to 3), checked by eye. Criterion 6 by inspection of `crates/vibe-editor/src/shell/hierarchy/tree.rs`.
