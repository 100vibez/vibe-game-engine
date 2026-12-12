# REQ-RND-014: The renderer measures the time of every pass

| Field | Value |
|---|---|
| ID | REQ-RND-014 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Step 1 of the Renderer Design, `docs/rendering/design.md` |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

When measuring is switched on, the renderer SHALL report for every pass of a frame how long the CPU took to record it and how long the GPU took to run it.

## Rationale

Today the only way to learn what an effect costs is to switch it off and compare whole frames. In the reference scene at 2560×1440 on an Apple M5, shadows alone add about 6 ms and SSAO alone 7 to 9 ms, but together with the other effects the cost of each is not visible. All passes run through the frame graph (`execute_passes` in `crates/vibe-renderer/src/graph/executor.rs`), and all of them leave `timestamp_writes` empty.

## Acceptance criteria

1. Every pass that ran is listed with its name, its CPU time and its GPU time, in the order in which the passes ran.
2. The report also has the CPU time of the steps before the graph: reading the world, and preparing the data of the frame.
3. On a machine without GPU timers, the GPU times are reported as missing and not as zero. Everything else works.
4. Reading the GPU times does not make a frame wait for the GPU. A report may arrive some frames later and names its frame.
5. Measuring is off by default, can be switched while the game runs, and does not change the picture.
6. The times can be shown in the debug overlay.

## Verification

Rendering feature tests for criteria 1, 2, 4 and 5 without looking at the size of the times. Criterion 3 by a test that creates the device without GPU timers. Criterion 6 by running the viewer of REQ-RND-016.

The rendering feature tests are in `crates/vibe-engine/tests/render_features/pass_times.rs`. The timer itself, with devices made with and without GPU timers, is tested in `crates/vibe-renderer/src/timing/tests.rs`.

| Criterion | How |
|---|---|
| 1 | `every_pass_that_ran_is_listed_once_in_order`, `a_pass_that_is_off_is_not_listed`; in the renderer, `check_report` compares the names with the order in which the graph ran them |
| 2 | `every_pass_that_ran_is_listed_once_in_order`: the steps `READ_WORLD` and `PREPARE_FRAME` |
| 3 | `without_gpu_timers_the_gpu_times_are_missing` makes the device without `TIMESTAMP_QUERY`. With only `TIMESTAMP_QUERY` (as on Apple GPUs), `reports_with_timestamps_at_the_start_of_passes_arrive_later` |
| 4 | `reports_with_timestamps_inside_encoders_arrive_later` and `..._at_the_start_of_passes_...`: no report exists right after its frame, and the next frame after the GPU is done collects it; `many_frames_without_waiting_give_reports_of_earlier_frames`. The timer polls the device only with `PollType::Poll`, which does not wait |
| 5 | `measuring_is_off_at_first_and_can_be_switched_while_running`, `measuring_does_not_change_the_picture` (equal bytes) |
| 6 | `DebugOverlay::add_frame_times` makes the lines; its unit tests check them. Seen on 2026-12-12 in the viewer of REQ-RND-016 (`examples/sponza-viewer`, key T) on an RTX 2080 Super: the two steps and the 15 passes of the frame, each pass with its CPU and GPU time |

## Notes

On Apple GPUs, `wgpu` 30 offers timers only at the start and end of a pass, not between commands. A graph pass that consists of several render or compute passes is the sum of them.

The times of passes also overlap on Apple GPUs: passes that do not depend on each other run at the same time, so their times do not add up to the time of the frame. Measured on an Apple M5 on 2026-12-04, two passes stamped 7.7 ms and 10.1 ms took 10.2 ms together. There the time of the whole frame is taken from the clock, and the cost of a part as the difference between frames with and without it.

Issue #101 replaces the text drawing of the debug overlay. This requirement does not depend on it, but the two touch the same file.
