# REQ-EDITOR-162: A long scene name is cut with an ellipsis, and the tooltip names the scene and its file

| Field | Value |
|---|---|
| ID | REQ-EDITOR-162 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #743; `docs/editor/design.md`, "Interaction rules" |
| Crates | `vibe-editor` |

## Requirement

The name on a scene tab SHALL be cut with an ellipsis when it is longer than the tab allows, the tabs SHALL share the width of the strip before it scrolls, and the tooltip of a tab SHALL give the scene's whole name and its file.

## Rationale

Scene files are often named for their variant ("Courtyard_Lighting_Night_Variant_02"); one such tab took a third of the strip, and many open scenes ran off its end. A cut name needs a way to read it whole, and scenes with the same name in different folders can only be told apart by their file.

## Acceptance criteria

1. A name is shown up to 200 points wide; a longer one is cut and ends in an ellipsis. A short name keeps its width: tabs are not padded to a common width.
2. When the tabs do not fit in the strip, the names are cut to an equal share of its width, down to 48 points; only past that does the strip scroll.
3. The tooltip of a tab shows the scene's whole name, then its file in the monospace style, relative to the project's folder when the file is in it, or "Not saved to a file yet"; and "Unsaved changes" when closing the scene would lose them.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/scene_tab_look.rs`, named `req_editor_162_*`: the tab of a long name is at most 200 points of name wide and a short tab is not padded, fifteen tabs fit in a window 1280 points wide (criteria 1 and 2), and the tooltip shows the whole name, the file relative to the project and the text of a scene with no file (criterion 3). The look of the cut name and of a tooltip is in the snapshot `scene_tab_states` (REQ-EDITOR-160).
