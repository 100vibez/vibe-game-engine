# REQ-EDITOR-052: Autosave is turned on and off in the Edit menu, and runs while the editor is open

| Field | Value |
|---|---|
| ID | REQ-EDITOR-052 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #129; issue #551 |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL offer an Autosave item in the Edit menu that turns autosave on and off, SHALL keep the choice in the preferences, and SHALL carry out autosave (REQ-EDITOR-046) while it runs.

## Rationale

Autosave could be turned on only by editing the preferences file, and since the old interface was removed (issue #144) nothing called it: the setting had no effect.

## Acceptance criteria

1. Edit > Autosave is shown selected while autosave is on. A click turns it on when it is off and off when it is on.
2. The choice is written to the preferences file at once and holds at the next start. It is off until the user turns it on.
3. With autosave on, the running editor writes the copies when the interval is over, also when no input arrives: it asks for a frame at the end of the interval. It writes them also while its window cannot draw, because it is minimised, hidden or covered by other windows: autosave does not wait for a frame.
4. Turning autosave on starts a new interval.

## Verification

`req_editor_052_the_edit_menu_turns_autosave_on_and_off` and `req_editor_052_the_running_editor_autosaves` in `crates/vibe-editor/tests/autosave.rs`.

`req_editor_052_turning_autosave_on_starts_a_new_interval` and `req_editor_052_the_editor_asks_for_a_frame_at_the_end_of_the_interval` in the same file check criterion 4 and the frame that the shell asks for (criterion 3), and `req_editor_052_autosave_runs_when_the_window_cannot_draw` checks the work that the window runs when it draws no frame (`EditorShell::run_without_frame`). Three window trials in `crates/vibe-editor/tests/window.rs` open a project whose scene has changes and leave the editor without input for 8 s, with autosave every second; all need a display. `req_editor_052_idle_window_autosaves` expects the copy, and, while the window was visible all along, a frame in the last 2 s. `req_editor_052_minimised_window_autosaves` minimises the window once the system has shown it, and expects the copy to have been written after the last frame. `req_editor_052_window_without_an_answer_to_a_redraw_autosaves` leaves every request for a redraw unanswered after three frames (`RunOptions::unanswered_after_frames`), which is what the editor sees of a window that the system shows no frame, and expects no further frame and the copy written after the last one. `req_editor_052_a_redraw_that_is_not_answered_does_not_hold_the_work_back` in `crates/vibe-editor/src/window/waiting.rs` checks the decision of the loop and when it wakes. Without `run_without_frame`, no copy is written. A window that the system never shows, as while the screen is locked, is not minimised (`RunReport::minimised`) and draws every frame, so the trial has nothing to check and stops after the copy (#585). Only on macOS does a window that cannot be seen get no texture; elsewhere, and in CI, where Xvfb has no window manager to minimise it, the window goes on drawing, autosave runs in its frames, and the trial checks only the copy.

## Notes

The interval is the preference `auto_save_interval_secs`, 300 seconds by default; it is chosen in the Edit menu (REQ-EDITOR-065). The item is in the Edit menu, not the File menu, so that this change and the pull request of issue #125, which changes the picture of the File menu, do not touch the same snapshot; it can move later.

Before #551, autosave ran only in a frame. macOS gives no texture to a window that was visible and is no longer (wgpu reports `Occluded`), so a minimised or covered editor drew no frame and wrote no copy. The window now calls `EditorShell::run_without_frame` when it cannot draw, which also writes the list of open scenes (REQ-EDITOR-031). While it cannot draw, it tries again every 100 ms.

Before #1693, that work still waited for an event of the window: the loop asked for a redraw and did the work when the redraw came. On Wayland the window library holds the redraw back until the system asks the window for a frame, and a system that does not show the window may not ask. The window trials failed so twice on Linux while the desktop was locked, with one frame presented and none skipped. Which state of the system does it is not shown by a run: a display that is switched off does not, the trial passes there without this change. The loop now notes when it asked, wakes by its own wait when the answer is 100 ms overdue, and does the work without a frame; it draws no frame to get there, and it goes on every 100 ms until a redraw comes.
