# REQ-EDITOR-038: A saved pane layout that cannot be used gives the default layout

| Field | Value |
|---|---|
| ID | REQ-EDITOR-038 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #93; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

When the saved pane layout cannot be used, the egui editor SHALL start with the default layout and SHALL keep the other preferences.

## Rationale

The saved layout (REQ-EDITOR-037) can come from another version of the editor, which has other panes or another form of the layout, or the file can be damaged or edited by hand. None of these may stop the editor from starting or cost the user the rest of the preferences.

## Acceptance criteria

1. The default layout is used when the saved layout has another version, is not a layout, names a pane the editor does not have, lacks a pane of the editor, has a pane twice, has an open tab that does not exist, has an empty tab group, row or column, or has a share of space that is missing or not positive.
2. In those cases the other preferences in the file are used.
3. A preferences file that has no saved layout, such as one written before the layout was saved, loads with its preferences and the default layout.
4. A preferences file that is not valid JSON gives the default preferences and the default layout.
5. The editor starts without showing an error; the reason is written to the log as a warning.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/layout.rs`, named `req_editor_038_*`. Criterion 5 is checked by inspection of `crates/vibe-editor/src/shell/saved_layout.rs`.

## Notes

The set of panes a saved layout must hold is the set of the default layout, so a pane added to the editor later makes older saved layouts give the default layout.
