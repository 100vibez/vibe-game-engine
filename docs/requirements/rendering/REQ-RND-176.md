# REQ-RND-176: The sun's shadow maps take turns while the camera moves

| Field | Value |
|---|---|
| ID | REQ-RND-176 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1757: single frames of a drive took much longer than their neighbours |
| Crates | `vibe-renderer` |

## Requirement

Of the shadow maps of a directional light that are due only because the camera has moved, a frame SHALL draw at most one, and each SHALL get its turn. A map that shows nothing yet, or something that is no longer so, SHALL NOT wait.

## Rationale

[REQ-RND-018](REQ-RND-018.md) keeps a map until the camera has left its centre by a tenth of its reach. Each map has its own rhythm, and nothing kept two of them apart. On a drive at 28 m/s with four maps, 6 % of the frames drew two or three maps. On an Apple M5 they spent 5.8 ms in the pass on the mean and up to 9.6 ms, where a frame without a due map spent 2.3 ms. A person sees an uneven frame sooner than a slightly longer one.

A map that waits is not wrong. It is right for the place where it was drawn, its shadow edges stay where they are ([REQ-RND-006](REQ-RND-006.md)), and it only ends nearer in front of the camera. From there on the next map is read, which has larger texels.

## Acceptance criteria

1. A camera moves at 28 m/s and 60 frames a second along a row of objects, on a way on which two maps fall due in the same frame. After the first frame, no frame draws more than one map. The same holds for 60 m/s, and for 28 m/s at 30 frames a second.
2. On that way every map is drawn again as often as its reach asks for, and the camera gets no further from the centre of a map than three tenths of its reach.
3. These do not wait, whatever else a frame draws: a map that is drawn for the first time; every map in which something that stands still has changed; every map after the light has turned or a setting of the maps has changed; and every map from which the camera is further away than three tenths of its reach, as after a jump.
4. When something that stands still changes in every frame, a map that is due by the camera's way alone is still drawn before the camera is further away than three tenths of its reach and the way of one frame.

## Verification

| Criterion | Test |
|---|---|
| 1, 2 | `req_rnd_176_a_camera_that_moves_draws_one_map_a_frame` in `crates/vibe-engine/tests/render_features/shadow_maps_in_turn.rs`; `req_rnd_176_one_map_a_frame_and_each_gets_its_turn` and `req_rnd_176_the_one_that_has_waited_longest_comes_first` in `crates/vibe-renderer/src/pass/shadow_pass/turns.rs` |
| 3 | `req_rnd_176_a_change_of_what_stands_still_does_not_wait` and `req_rnd_176_a_camera_that_jumps_has_its_maps_at_once` in `shadow_maps_in_turn.rs`; `req_rnd_176_what_cannot_wait_is_drawn_at_once` in `turns.rs`; `req_rnd_018_a_light_that_turns_draws_all_maps` and `req_rnd_018_new_settings_and_a_new_size_of_the_window_change_no_rule` in `shadow_maps.rs` |
| 4 | `req_rnd_176_a_change_in_every_frame_shuts_no_map_out` |

## Notes

**Which one comes first:** the one that has waited longest, and of those that have waited equally long the nearest. If the nearest always came first, a camera that is fast enough to need the first map in every frame would keep all the others waiting.

**Always on.** There is no setting for it: it takes nothing from the picture that a level could give back.

**Measured** on an Apple M5 at 1920 × 1080, on 595 m of a drive through a wood and along rock walls, 1,347 frames, each the faster of two runs. The step is the difference of the time on the graphics card between two frames that follow each other.

| | Frames with two or three maps | Worst frame on the card | Largest step | Mean |
|---|---|---|---|---|
| Four maps of 1536 pixels, before | 75 | 20.7 ms | 4.9 ms | 14.6 ms |
| Four maps of 1536 pixels, now | 0 | 18.2 ms | 2.5 ms | 14.6 ms |
| Two maps of 1024 pixels, before | 4 | 15.8 ms | 1.7 ms | 12.5 ms |
| Two maps of 1024 pixels, now | 0 | 16.0 ms | 1.4 ms | 12.5 ms |

With two maps the times are the same within what two runs differ by. In 57 of these frames that were compared with those from before, at most 0.07 % of the pixels differ by more than 8 of 255 steps: a shadow becomes sharp where the next finer map begins, and it does so a frame earlier or later than before.

**What it does not do.** The mean time stays as it was, since every map is drawn as often as before. Objects that move are still drawn onto each map that has them, in every frame.
