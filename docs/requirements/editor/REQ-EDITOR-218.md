# REQ-EDITOR-218: Project Settings marks a changed value and puts it back

| Field | Value |
|---|---|
| ID | REQ-EDITOR-218 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #793; `docs/editor/design.md`, "Principles" ("changed from the default") |
| Crates | `vibe-editor` |

## Requirement

The Project Settings window SHALL mark each setting whose value differs from the default, and SHALL put back to the default one setting or every setting of a section.

## Rationale

Nothing in the window told a value the user chose from the one the project started with, and the way back was to remember it.

## Acceptance criteria

1. The default of a setting is its value in the settings of a new project (REQ-EDITOR-096, criterion 5).
2. A setting that differs has a dot of `accent` at the left of its name, its name in `text.primary` instead of `text.secondary`, and a reset button at the end of its row; one that does not has neither.
3. The reset button of a row puts that setting back; the Reset button of a section, shown while one of its settings differs, puts back every setting of the section that the search shows. Each is written to the file at once, as any change.

## Verification

| Criterion | Test |
|---|---|
| 1, 2, 3 | `req_editor_218_a_changed_value_is_marked_and_put_back` in `crates/vibe-editor/tests/project_settings.rs` |
| 2 | The snapshot `tests/snapshots/project_settings.png` |
