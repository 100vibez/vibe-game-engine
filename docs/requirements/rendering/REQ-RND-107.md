# REQ-RND-107: A frame that the GPU queue refused is reported and leaves nothing behind that later frames trust

| Field | Value |
|---|---|
| ID | REQ-RND-107 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1290, tracker #1092 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

When the GPU queue refuses the commands of a frame, the render graph SHALL report an error for that frame and SHALL NOT count it as drawn, and nothing that the frame only recorded SHALL count as done on the GPU in a later frame.

## Rationale

A frame is recorded first and handed to the queue at its end. While it is recorded, its passes note what they did: the structure of a ray scene is built, the times of the passes are on their way. The queue can refuse the commands, because the device is gone or because the library found a fault in them. The graph ignored that and reported a frame that was drawn. A ray scene then traced against a structure that was never built, in every later frame, and the timer waited for times of a frame that never ran.

## Acceptance criteria

1. A frame whose commands the queue refused is the error `GraphExecuteError::SubmissionRefused` of the graph, on each way to run a graph: plain, with the times of its passes, and pass by pass for the cost of each. It is the error of the engine's frame too. This holds when the device is gone, and when the library refuses one frame and the device lives on. It holds too when a pass gave a part of the frame to the queue before the end of the frame and the queue refused that part, whatever it answers for the parts after it.
2. A refused frame is not counted by the graph, and the token of its recording says that the queue refused it. The frame after it is drawn and counted as before.
3. The timer takes nothing of a refused frame: no report of it arrives, and the frames after it have their reports, with the GPU times where the device has timers.
4. The top structure of a ray scene counts as built only when the queue took the recording that builds it. After a refused frame the next frame builds it again, and its rays hit what is there. In the engine every frame has a token of its own for this, also a frame that is refused.
5. Where the library cannot say whether the queue took a frame, as in a browser, the frame is not an error and its token says neither "taken" nor "refused".

## Verification

| Criterion | How |
|---|---|
| 1, 2 | `req_rnd_107_a_refused_frame_is_an_error_of_the_graph_and_is_not_counted` in `crates/vibe-renderer/src/timing/tests/refused.rs`, on each of the three ways: one frame is refused while the device lives on (a pass copies from a buffer that is destroyed before the frame is submitted), then the device is destroyed. A frame in parts: `req_rnd_107_a_frame_whose_first_part_is_refused_is_an_error_of_the_graph` in `crates/vibe-renderer/src/timing/tests/in_parts.rs`, on the three ways (a pass spoils the first part, a second pass hands it over with `GraphSubmission::hand_over`, a third pass is in the last part, which the queue takes), and without a GPU the two tests `req_rnd_107_*` in `crates/vibe-renderer/src/graph/imports.rs`. For the engine's frame: `req_rnd_107_every_frame_has_a_token_and_a_refused_frame_is_an_error` in `crates/vibe-engine/src/render/state/counts/tests.rs`, which reads the token that the passes get and finds it taken, taken and refused |
| 3 | The three tests `req_rnd_107_the_timer_takes_nothing_of_a_refused_frame_*` in the same file of the renderer: without GPU timers, with timestamps of passes and with timestamps inside encoders |
| 4 | `req_rnd_107_a_moved_ray_scene_is_built_again_after_a_refused_recording` in `crates/vibe-renderer/src/rays/tests/refused.rs`, on a device with ray queries; the two tests `req_rnd_107_*` in `crates/vibe-renderer/src/rays/built.rs` without a GPU; the token of each frame by the test of the engine above |
| 5 | By reading `taken` in `crates/vibe-renderer/src/graph/imports.rs`. No test runs in a browser |

Each test of criteria 1 to 4 fails without the repair. The tests of the kept lamp maps of [REQ-RND-092](REQ-RND-092.md), which use the same token, are unchanged.

## Notes

**Not met: other state that a frame only records** (#1407). The criteria above check the error, the count, the timer and the top structure of a ray scene. Other passes also note something while the frame is recorded and rely on it in a later frame: the histories of the temporal pass and of the soft shadows by rays, the kept cascades of the sun, the schedule of the reflection probes, the copy and the clear of the probes at a change of scene, the first frame of the exposure, the kept picture before a change of scene, the former camera and the former places, and what the window does with a refused frame. #1407 has the full list, each with the line that moves on and the line that reads it. This requirement stays Implemented, and is not set to Verified, until every item of that list takes what it keeps only from a frame that the queue took.

**In a browser** the token of a frame never says "taken" (criterion 5), so whatever waits for it is done again in every frame there. Today that is the kept lamp maps of REQ-RND-092, and it was so before this requirement (#1422). The ray structure is not concerned: the hardware scene is not built for a browser.

**When the queue refuses a frame.** Read in the library, version 31.0.1: the device is lost or destroyed; a command buffer fails validation when it is submitted; or the back end refuses the commands, after which the device counts as lost. A lost device is silent: the library calls the device-lost callback and no error handler, and the engine does not make a new device (#1408), so every later frame is then this error. A back end without memory is not silent: the library loses the device and also raises an out-of-memory error, which goes where a validation error goes. A validation error ends the program unless the program catches it, so a refused frame with a live device is seen today only by a program that does. The amendment of 26 December 2026 of [ADR-0170](../../decisions/ADR-0170-renderer-ray-queries-and-scene.md) has the cases and the choice.

**What the window does with the error** is not part of this requirement: it logs a warning for each such frame and goes on (#1407, #1408).
