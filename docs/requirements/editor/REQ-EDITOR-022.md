# REQ-EDITOR-022: The Console filters its lines by level and by text

| Field | Value |
|---|---|
| ID | REQ-EDITOR-022 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #71; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The Console pane SHALL show only the lines whose level is switched on and whose message contains the text of its search field, ignoring letter case.

## Rationale

A user looking for what went wrong needs the warnings and errors without the routine messages, or the lines about one scene. The old Console has four exclusive buttons (All, Info, Warn, Error), so warnings and errors cannot be shown together, and it has no search.

## Acceptance criteria

1. The buttons Info, Warn and Error each switch their level on or off; at start all three are on. A button that is on is shown selected.
2. Each button shows the number of kept lines of its level, for example "Warn (2)", whatever the filters and the search text.
3. A line is shown when its level is on and its message contains the search text. Letter case is ignored. The level name is not part of what is searched. An empty search field matches every line.
4. A hidden line is not removed: switching its level back on, or emptying the search field, shows it again.
5. When lines are kept but none is shown, the pane says "No message matches the filters".

## Verification

Tests in `crates/vibe-editor/tests/console.rs`, named `req_editor_022_*`: tests of the console's store with no interface, and tests with `egui_kittest` that click the buttons and type in the search field.

## Notes

The filters and the search text last for the run of the editor, also across Window > Reset Layout. They are not saved between runs.
