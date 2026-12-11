# REQ-EDITOR-052: Autosave is turned on and off in the Edit menu, and runs while the editor is open

| Field | Value |
|---|---|
| ID | REQ-EDITOR-052 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #129 |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL offer an Autosave item in the Edit menu that turns autosave on and off, SHALL keep the choice in the preferences, and SHALL carry out autosave (REQ-EDITOR-046) while it runs.

## Rationale

Autosave could be turned on only by editing the preferences file, and since the old interface was removed (issue #144) nothing called it: the setting had no effect.

## Acceptance criteria

1. Edit > Autosave is shown selected while autosave is on. A click turns it on when it is off and off when it is on.
2. The choice is written to the preferences file at once and holds at the next start. It is off until the user turns it on.
3. With autosave on, the running editor writes the copies when the interval is over, also when no input arrives: it asks for a frame at the end of the interval.
4. Turning autosave on starts a new interval.

## Verification

`req_editor_052_the_edit_menu_turns_autosave_on_and_off` and `req_editor_052_the_running_editor_autosaves` in `crates/vibe-editor/tests/autosave.rs`.

**Not covered by a test yet (#474):** criterion 3: that a frame is drawn at the end of the interval when no input arrives; criterion 4: that turning autosave on starts a new interval.

## Notes

The interval is the preference `auto_save_interval_secs`, 300 seconds by default; it is chosen in the Edit menu (REQ-EDITOR-065). The item is in the Edit menu, not the File menu, so that this change and the pull request of issue #125, which changes the picture of the File menu, do not touch the same snapshot; it can move later.
