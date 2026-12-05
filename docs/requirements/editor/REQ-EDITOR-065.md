# REQ-EDITOR-065: The interval of autosave is chosen in the Edit menu

| Field | Value |
|---|---|
| ID | REQ-EDITOR-065 |
| Area | Editor |
| Priority | Low |
| Status | Verified |
| Source | Issue #190 |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL offer the choices 1 minute, 5 minutes, 10 minutes and 30 minutes for the interval of autosave (REQ-EDITOR-046) in the Edit menu, and SHALL keep the choice in the preferences.

## Rationale

The interval could be changed only by editing the preferences file, with the editor closed.

## Acceptance criteria

1. Edit > Autosave Every is a submenu with the items "1 minute", "5 minutes", "10 minutes" and "30 minutes". The item that equals the interval is shown selected. The interval is five minutes until the user changes it.
2. A click on an item makes it the interval and writes it to the preferences file at once. It does not turn autosave on or off.
3. An interval from the preferences file that is none of the four stays in force, and no item is shown selected.
4. A new interval is counted from the moment the running one started: a round is due as soon as the new interval has passed since the last save or autosave round.

## Verification

Tests in `crates/vibe-editor/tests/autosave.rs`, named `req_editor_065_*`: with `egui_kittest` for the menu, and with the session alone for criterion 4.

## Notes

The submenu can be used while autosave is off; the interval then holds from the moment autosave is turned on. The session operation is `EditorSession::set_autosave_interval`.
