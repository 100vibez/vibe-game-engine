# REQ-EDITOR-042: The Window menu shows and hides the panes

| Field | Value |
|---|---|
| ID | REQ-EDITOR-042 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #47; issue #73; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Window menu SHALL have one item for each pane that hides the pane when it is shown and shows it when it is hidden, and an item that puts the panes back in the default layout.

## Rationale

A pane that is not needed takes room from the others. In the old interface only the Console can be hidden; the items for the other panes do nothing.

## Acceptance criteria

1. The Window menu lists Hierarchy, Viewport, Inspector, Assets and Console. The item of a pane that is shown is shown selected.
2. A click on the item of a shown pane hides it; the other panes take its room.
3. A click on the item of a hidden pane shows it where it was. In a group of tabs it becomes the tab in front.
4. The backquote key does the same for the Console.
5. Reset Layout shows every pane in the default layout.

## Verification

`req_editor_042_a_pane_is_hidden_and_shown_from_the_window_menu` in `crates/vibe-editor/tests/menus.rs`.

## Notes

Which panes are hidden is not saved with the layout (REQ-EDITOR-037): at the next start every pane is shown.
