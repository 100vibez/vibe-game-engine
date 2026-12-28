# REQ-RND-013: The renderer counts its work in every frame

| Field | Value |
|---|---|
| ID | REQ-RND-013 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Step 1 of the Renderer Design, `docs/rendering/design.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

After every frame, the renderer SHALL report how much work the frame was, as numbers that do not depend on the speed of the machine.

## Rationale

The assessment of 2026-12-03 found that most of a frame with many objects goes into creating and destroying GPU buffers whose contents did not change (`prepare_resources` in `crates/vibe-engine/src/render/state.rs`). Nothing in the engine shows this; it took a profiler. Times differ between machines and say little on the software driver of CI. Counts are the same everywhere, so a test can hold on to them.

## Acceptance criteria

1. The report contains the number of draw calls, of drawn triangles, of created buffers, textures, bind groups and pipelines, and of bytes sent to the GPU. The draw calls and triangles of what the camera sees and of each shadow map of the sun are there on their own too (REQ-RND-155).
2. It is available to a game, and to a test that draws without a window.
3. The same scene, settings and size give the same numbers in two runs.
4. With one more visible object, the draw calls and triangles grow by what that object needs in every pass that draws it.
5. Work in passes that are switched off is not counted.
6. The numbers cover everything the renderer does for the frame, including what passes create themselves.

## Verification

Tests that draw without a window and compare only the counts are in `crates/vibe-engine/tests/frame_counts.rs`; how the counts are collected is tested in `crates/vibe-renderer/src/work.rs`.

| Criterion | How |
|---|---|
| 1 | `a_frame_reports_its_draws_objects_and_uploads` |
| 2 | `HeadlessRenderer::frame_counts` in these tests, and `RenderState::frame_counts` for a game |
| 3 | `the_same_scene_gives_the_same_counts_in_two_runs` |
| 4 | `one_more_object_adds_its_triangles_in_every_pass_that_draws_it` |
| 5 | `passes_that_are_switched_off_are_not_counted` |
| 6 | The renderer creates, uploads and draws only through the counted methods of `vibe_renderer::work`: `crates/vibe-renderer/clippy.toml` forbids the methods of `wgpu` that they replace. In `vibe-engine` the places are in `crates/vibe-engine/src/render/` and were found by inspection. `a_new_size_counts_towards_the_next_frame`, and `req_text_004_the_counts_of_a_frame_have_the_work_of_the_overlay` |

**Not counted:** the objects that the library `block_compression` creates inside itself when textures are compressed on the GPU; the engine's own buffer and upload around it are counted.

The status becomes `Verified` when the report was compared once with a capture of a GPU debugger.

## Notes

The targets of step 3, such as "a still scene creates no GPU objects", are checked with these numbers. This requirement only asks for the numbers, not for good ones.

The work of the debug overlay is counted since #498: it is drawn within the frame that is counted. Not covered: the work of the editor's own renderer.
