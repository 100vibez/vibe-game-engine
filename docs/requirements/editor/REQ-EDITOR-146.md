# REQ-EDITOR-146: The viewport shows measured statistics of its frames

| Field | Value |
|---|---|
| ID | REQ-EDITOR-146 |
| Area | Editor |
| Priority | Low |
| Status | Implemented |
| Source | Issue #668; `docs/editor/design.md`, "Viewport" |
| Crates | `vibe-editor` |

## Requirement

While the statistics are turned on, the viewport SHALL show at its bottom left the frame rate and the time of a frame of the editor, the number of entities of the scene, the draw calls and triangles of the last picture, the size of the picture in pixels and the GPU and its backend, every number measured from the running editor and none of them estimated.

## Rationale

A user who builds a scene needs to see what it costs while building it. The prototype showed made-up numbers; the editor's numbers have to be the real ones, or they mislead.

## Acceptance criteria

1. A toggle in the right group turns the statistics on and off; they are off when the editor starts.
2. The frame rate is the number of frames the editor presented in the last second, and the frame time the mean time between them, both measured by the clock. While the statistics show, the editor draws frames one after the other, so that the rate is that of the editor at work, not of an idle window.
3. Entities is the number of entities of the active scene; draw calls and triangles are those that the engine's renderer counted for the last picture of the scene (`FrameCounts`).
4. The size is the size of the picture in physical pixels, and the GPU and backend are those of the adapter the editor draws with ("Apple M5 · Metal").
5. The lines are in Mono on `scrim`, 8 points from the bottom left corner, and do not cover the messages of REQ-EDITOR-140.

## Verification

`req_editor_146_the_statistics_show_what_was_measured` in `crates/vibe-editor/tests/viewport_tools/controls.rs` gives the pane known measurements and finds each line; unit tests `req_editor_146_*` in `crates/vibe-editor/src/shell/viewport/stats.rs` check the frame rate over the last second. The GPU test `req_editor_146_the_counts_are_those_of_the_last_picture` in `crates/vibe-editor/tests/viewport_renderer/view.rs` checks that the counts come from the last picture.
