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

The editor SHALL open its window, present frames to it and close without an error.

## Rationale

Rule 3 of ADR-0002: at least one automated test opens a real window. The upgrade to wgpu 30 broke the creation of the surface of every windowed program while all tests passed, because no test opened a window. While this requirement was implemented, its test found a crash at exit (the surface outlived the event loop) that no headless test could find.

## Acceptance criteria

1. Started with a limit of N frames, the editor presents N frames to a real window and returns without an error.
2. Closing the editor saves the preferences.
3. A failure to create the window, the surface or the GPU device is returned as an error and is not a panic.

## Verification

`req_editor_005_window_presents_frames` in `crates/vibe-editor/tests/window.rs` covers criteria 1 and 2. The test has its own `main`, because a window needs the main thread, and is reported as ignored when the machine has no display. Criterion 3 is checked by inspection of `crates/vibe-editor/src/window/`: the set-up returns `WindowError`.

## Notes

CI has no display, so the test is ignored there today; running it in CI under a virtual display is part of issue #75. Until then it runs on the developer's machine with `cargo test -p vibe-editor --test window`.
