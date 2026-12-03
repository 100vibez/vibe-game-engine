# REQ-RND-013: The renderer counts its work in every frame

| Field | Value |
|---|---|
| ID | REQ-RND-013 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
| Source | Step 1 of the Renderer Design, `docs/rendering/design.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

After every frame, the renderer SHALL report how much work the frame was, as numbers that do not depend on the speed of the machine.

## Rationale

The assessment of 2026-12-03 found that most of a frame with many objects goes into creating and destroying GPU buffers whose contents did not change (`prepare_resources` in `crates/vibe-engine/src/render/state.rs`). Nothing in the engine shows this; it took a profiler. Times differ between machines and say little on the software driver of CI. Counts are the same everywhere, so a test can hold on to them.

## Acceptance criteria

1. The report contains the number of draw calls, of drawn triangles, of created buffers, textures, bind groups and pipelines, and of bytes sent to the GPU.
2. It is available to a game, and to a test that draws without a window.
3. The same scene, settings and size give the same numbers in two runs.
4. With one more visible object, the draw calls and triangles grow by what that object needs in every pass that draws it.
5. Work in passes that are switched off is not counted.
6. The numbers cover everything the renderer does for the frame, including what passes create themselves.

## Verification

Rendering feature tests for criteria 1 to 5: they draw small scenes with a known number of objects and compare the report. Criterion 6 by inspection of the places that create GPU objects, and by comparing the report with a capture of a GPU debugger once.

## Notes

The targets of step 3, such as "a still scene creates no GPU objects", are checked with these numbers. This requirement only asks for the numbers, not for good ones.

Not covered: the work of the debug overlay and of the editor's own renderer.
