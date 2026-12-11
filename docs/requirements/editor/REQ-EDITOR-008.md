# REQ-EDITOR-008: An entity is renamed in the Hierarchy

| Field | Value |
|---|---|
| ID | REQ-EDITOR-008 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #68; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Hierarchy pane SHALL let the user change the name of an entity in place, as one step that can be undone.

## Rationale

The old interface cannot rename an entity at all: the name is fixed when the entity is created (issue #47).

## Acceptance criteria

1. A double click on a row, or Rename in its context menu, replaces the name with a text field that holds the name and has the keyboard focus.
2. Enter, or moving the focus elsewhere, gives the entity the typed name; one undo brings back the old name.
3. Escape leaves the name unchanged and adds no undo step.
4. Spaces around the typed name are dropped. An empty name is refused and the old name stays.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/hierarchy/main.rs`, named `req_editor_008_*`. That spaces around the name are dropped (criterion 4) is checked by `req_editor_012_enter_renames_and_undo_brings_the_name_back` in `crates/vibe-editor/tests/inspector/main.rs`: the Hierarchy and the Inspector rename through the same operation of the session. That the text field holds the name and has the keyboard focus (criterion 1) is checked by `req_editor_008_the_rename_field_holds_the_name_and_has_the_focus` and `req_editor_008_a_double_click_starts_a_rename`.

## Notes

Two entities may have the same name: entities are identified by their id.
