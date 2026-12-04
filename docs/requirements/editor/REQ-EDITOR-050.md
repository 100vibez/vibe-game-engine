# REQ-EDITOR-050: Keys start, pause and stop play mode

| Field | Value |
|---|---|
| ID | REQ-EDITOR-050 |
| Area | Editor |
| Priority | Low |
| Status | Verified |
| Source | Issue #125 |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL enter play mode with F5, pause and resume it with F6, and leave it with Shift+F5.

## Rationale

Play, Pause and Stop were buttons of the viewport's toolbar only. Starting and stopping play is done often and the pointer is usually somewhere else.

## Acceptance criteria

1. F5 enters play mode when a scene is open and the editor is editing. In play mode F5 does nothing.
2. F6 pauses while playing and resumes while paused. While editing it does nothing.
3. Shift+F5 leaves play mode and does not start it. While editing it does nothing.
4. The keys do what the buttons of the toolbar do (REQ-EDITOR-029), and each button shows its key when the pointer rests on it.
5. The keys do nothing while a dialog is open or a text field has the keyboard.

## Verification

`req_editor_050_keys_play_pause_resume_and_stop` and `req_editor_050_the_play_keys_need_a_scene_and_no_dialog` in `crates/vibe-editor/tests/viewport_tools/keys.rs`. The text shown on a button under the pointer, and the rule for text fields (the general rule of REQ-EDITOR-041, criterion 6), have no test of their own here.

## Notes

The keys for starting and stopping are those of the Visual Studio debugger; other editors use other keys (Unity Ctrl+P, Godot F5, F7 and F8). They are shortcuts like those of the menus (REQ-EDITOR-041), but have no menu item.
