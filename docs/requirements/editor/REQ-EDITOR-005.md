# REQ-EDITOR-005: The editor opens its window and presents frames

| Field | Value |
|---|---|
| ID | REQ-EDITOR-005 |
| Area | Editor |
| Priority | Critical |
| Status | Verified |
| Source | `docs/decisions/ADR-0002-editor-ui-toolkit.md`; issue #67 |
| Crates | `vibe-editor` |

## Requirement

The editor SHALL open its window, present frames to it and close without an error, and SHALL draw a frame only when input arrives or the interface asks for one.

## Rationale

Rule 3 of ADR-0002: at least one automated test opens a real window. The upgrade to wgpu 30 broke the creation of the surface of every windowed program while all tests passed, because no test opened a window. While this requirement was implemented, its test found a crash at exit (the surface outlived the event loop) that no headless test could find.

Until issue #126 the window asked for a new frame after every frame. An idle editor used a whole processor core, and a window that got no texture to draw into, as when it is hidden, asked again without a pause.

## Acceptance criteria

1. Started with a limit of N frames, the editor presents N frames to a real window and returns without an error.
2. Closing the editor saves the preferences.
3. A failure to create the window, the surface or the GPU device is returned as an error and is not a panic.
4. With no input, the editor stops presenting frames once the interface asks for no more: after the frames of its start, none is presented.
5. When the window gives no texture to draw into, the editor tries again after a pause of 100 ms, not at once.
6. Started with a time limit, the editor closes when the time is over, whatever it presented.

## Verification

In `crates/vibe-editor/src/window/mod.rs`, `req_editor_005_queued_redraws_after_exit_do_not_draw` checks that queued callbacks draw no more frames after exit is requested (criterion 1). `req_editor_005_exit_stops_redraw_requests_and_repeated_exit` checks that the editor then neither requests another frame nor exits again when a deadline is due (criteria 1 and 6).

`req_editor_005_window_presents_frames` in `crates/vibe-editor/tests/window.rs` covers criteria 1 and 2; it has a time limit of 60 s, after which it fails and says how many frames were presented. `req_editor_005_idle_window_draws_no_frames` covers criteria 4 and 6: it runs the editor for 8 s with no input and checks that the last frame was presented at least 1 s before the end. The binary has its own `main`, because a window needs the main thread, and starts itself again for each test, because a process can have only one event loop. The tests are reported as ignored when the machine has no display. Criteria 3 and 5 are checked by inspection of `crates/vibe-editor/src/window/`: the set-up returns `WindowError`, and a frame that was not presented sets the next one 100 ms later.

## Notes

CI runs the tests on a virtual display (`xvfb-run`, issue #75). On a developer's machine they run with `cargo test -p vibe-editor --test window`. Moving the pointer over the window during the idle test is input and can make it fail.

When the next frame is due is egui's answer for each frame (`repaint_delay`): at once during an animation, after a delay for a timer such as the poll for thumbnails, and never while nothing changes.
