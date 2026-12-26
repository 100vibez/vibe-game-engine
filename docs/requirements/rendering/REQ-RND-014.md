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

1. Every pass that ran is listed with its name, its CPU time and its GPU time, in the order in which the passes ran. The GPU time is what the pass adds to the frame. On a GPU that takes the time only at the start and the end of a render or compute pass, one that only copies, clears, builds acceleration structures or has no work is reported without a GPU time.
2. The report also has the CPU time of the steps before the graph: reading the world, and preparing the data of the frame.
3. On a machine without GPU timers, the GPU times are reported as missing and not as zero. Everything else works.
4. Reading the GPU times does not make a frame wait for the GPU. A report may arrive some frames later and names its frame.
5. Measuring is off by default, can be switched while the game runs, and does not change the picture.
6. The times can be shown in the debug overlay.
7. Every render and compute pass of the frame graph is measured on such a GPU too, and a game can start its own passes in the same way.

## Verification

Rendering feature tests for criteria 1, 2, 4 and 5 without looking at the size of the times, except that two tests of criterion 1 compare known amounts of work. Criterion 3 by a test that creates the device without GPU timers. Criterion 6 by running the viewer of REQ-RND-016.

The rendering feature tests are in `crates/vibe-engine/tests/render_features/pass_times.rs`. The timer itself, with devices made with and without GPU timers, is tested in `crates/vibe-renderer/src/timing/tests.rs`.

| Criterion | How |
|---|---|
| 1 | `every_pass_that_ran_is_listed_once_in_order`, `a_pass_that_is_off_is_not_listed`; in the renderer, `check_report` compares the names with the order in which the graph ran them. `times_between_the_passes_follow_the_work` and `times_of_the_passes_themselves_follow_the_work`: eight times the work takes more than three times as long, by the medians, also when the passes change places from frame to frame. `a_pass_takes_the_time_that_it_adds_to_those_that_ended_before_it`: passes that overlap, contain each other or run in another order |
| 2 | `every_pass_that_ran_is_listed_once_in_order`: the steps `READ_WORLD` and `PREPARE_FRAME` |
| 3 | `without_gpu_timers_the_gpu_times_are_missing` makes the device without `TIMESTAMP_QUERY`. With only `TIMESTAMP_QUERY` (as on Apple GPUs), a pass whose timestamps the GPU did not write has no time either: `a_pass_without_valid_timestamps_has_no_time`, `a_frame_without_passes_of_the_gpu_has_a_report_without_times` |
| 4 | `reports_with_timestamps_inside_encoders_arrive_later` and `reports_with_timestamps_of_the_passes_arrive_later`: no report exists right after its frame, and the next frame after the GPU is done collects it, or the one after that where the passes write the timestamps; `many_frames_without_waiting_give_reports_of_earlier_frames`. The timer polls the device only with `PollType::Poll`, which does not wait |
| 5 | `measuring_is_off_at_first_and_can_be_switched_while_running`, `measuring_does_not_change_the_picture` (equal bytes) |
| 6 | `DebugOverlay::add_frame_times` makes the lines; its unit tests check them. Seen on 2026-12-12 in the viewer of REQ-RND-016 (`examples/sponza-viewer`, key T) on an RTX 2080 Super: the two steps and the 15 passes of the frame, each pass with its CPU and GPU time |
| 7 | Passes start with `TimedEncoder` (`vibe_renderer::timing`, also in `work::prelude`). `crates/vibe-renderer/clippy.toml` forbids the methods of `wgpu` that it replaces. Outside that crate, the passes of the graph are those of games: `game_features.rs` and `without_surface.rs` in the rendering feature tests start theirs with it |

## Notes

On Apple GPUs, `wgpu` offers timers only at the start and the end of a pass, not between commands. Every render and compute pass of the renderer is therefore started with `TimedEncoder` and writes its own two timestamps while the frame is measured. Until #1281 an empty compute pass before each pass of the graph wrote them. A pass without work writes no timestamp there, so all times on an Apple M5 were zero. Two rules follow from what was measured on it:

- The timestamps are copied after the GPU has finished the frame. A copy in the same submission gave some of them from the frame before.
- A pass without work leaves the old values in its queries. The timer knows them by their age, and the pass has no time.

The GPU time of a pass is what it adds to the frame. An Apple GPU works on the vertices of a pass while the pixels of earlier passes are still being drawn, so the time from the start of a pass to its end has the others in it: at 2560×1440 on an Apple M5, the passes `opaque`, `bloom` and `tonemap` each came to more than 2 ms in a frame of 2.7 ms. What counts is therefore the time in which a pass ran and no pass that ended before it did. The order of the ends counts and not that of the graph: when the GPU had other work too, it ran `air_volume` after `ssao`, which does not need it. In the scene of `pass_times.rs` this gives SSAO 1.19 ms and bloom 0.31 ms. By the clock, frames without them are 1.27 ms and 0.45 ms shorter. Where the last tenths of a millisecond matter, the clock decides. Measured on 2026-12-25; measuring itself makes the frame 0.01 to 0.07 ms longer.

Copies, clears and builds of acceleration structures are not in the times there, and neither is a pass that is begun without `TimedEncoder`. They are still work for the GPU: a pass that runs beside them gets that time.

A frame that the GPU queue refused has no report: [REQ-RND-107](REQ-RND-107.md).

Issue #101 replaces the text drawing of the debug overlay. This requirement does not depend on it, but the two touch the same file.
