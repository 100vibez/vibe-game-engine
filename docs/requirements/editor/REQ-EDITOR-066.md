# REQ-EDITOR-066: The Window menu offers arrangements of the panes

| Field | Value |
|---|---|
| ID | REQ-EDITOR-066 |
| Area | Editor |
| Priority | Low |
| Status | Verified |
| Source | Issue #194 |
| Crates | `vibe-editor` |

## Requirement

The Window menu SHALL offer the arrangements Standard, Wide Viewport and Debug, and a choice SHALL show every pane in that arrangement.

## Rationale

Placing five panes by hand takes several drags. A task such as reading the Console while a scene changes, or looking at a scene in as much room as possible, needs the same arrangement each time.

## Acceptance criteria

1. Window > Layout is a submenu with the items Standard, Wide Viewport and Debug.
2. Standard is the default layout (REQ-EDITOR-002), the same as Reset Layout gives.
3. Wide Viewport puts the Viewport over the whole width, and under it, from left to right, Hierarchy, a tab group of Assets and Console, and Inspector.
4. Debug puts a tab group of Hierarchy and Assets on the left and Inspector on the right; between them the Viewport is above the Console, each with half of the height.
5. A choice shows the panes that were hidden.
6. The chosen arrangement is saved and restored like any pane layout (REQ-EDITOR-037). The panes can be moved afterwards; no item is shown selected.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/layout.rs`, named `req_editor_066_*`. They compare the places of the tabs of the panes; no snapshot shows the two new arrangements.

## Notes

The old interface had presets with the same three names. Their code was removed with it (issue #144), so the arrangements are defined anew and need not equal the old ones.
