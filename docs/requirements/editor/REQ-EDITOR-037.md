# REQ-EDITOR-037: The egui editor saves the pane layout and restores it at start

| Field | Value |
|---|---|
| ID | REQ-EDITOR-037 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #93; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The egui editor SHALL save the arrangement of its panes with the preferences when its window closes, and SHALL start with the saved arrangement.

## Rationale

The panes can be dragged into other places, grouped as tabs and resized (REQ-EDITOR-002). Without a saved layout the user has to arrange them again at every start. The old interface keeps its layout in the preference `dock_layout`, whose type is defined by `vibe-ui`; the egui editor cannot use that type, and the old interface still needs the field until it is removed (issue #77).

## Acceptance criteria

1. After a restart with the same preferences file, the panes are in the same places: the same rows, columns and tab groups, in the same order, with the same division of space and the same open tab in each group.
2. Closing the window, by File > Exit or by the window's close button, writes the layout to the preferences file.
3. After Window > Reset Layout, the layout that is saved is the default one.
4. The layout is kept in a preference of its own that uses no `vibe-ui` type. Loading and saving the preferences, as both programs do, keeps that preference and `dock_layout`.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/layout.rs`, named `req_editor_037_*`. They change the layout through the interface (a tab, a divider) or write a moved layout into the preferences file, save it to disk, and start a second shell from the same file. `req_editor_005_window_presents_frames` in `crates/vibe-editor/tests/window.rs` checks that the file written when the window closes holds the layout.

## Notes

The layout is saved when the window closes, not each time it changes, so a crash loses the changes made since the start. The preference is `pane_layout`. Its value has a version number and describes the tree of rows, columns and tab groups with the panes by name; it is not the serde form of `egui_tiles::Tree`, so that an update of `egui_tiles` does not make saved layouts unusable.
