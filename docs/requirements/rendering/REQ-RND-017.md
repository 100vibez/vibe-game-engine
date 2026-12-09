# REQ-RND-017: Ambient occlusion costs little

| Field | Value |
|---|---|
| ID | REQ-RND-017 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Measurements in issue #100 |
| Crates | `vibe-renderer` |

## Requirement

At its default quality, screen-space ambient occlusion SHALL take at most 1.2 ms of GPU time in the base scene of Intel Sponza at 1920×1080 on an Apple M5, without visible errors at edges.

## Rationale

Before this was implemented, the pass took about 4.3 ms, a fifth of the frame. It looked at 32 samples for every pixel of the picture, and then blurred the full picture four times. Ambient occlusion is soft, so it does not need the full resolution.

## Acceptance criteria

1. The time is kept, measured as the requirement says.
2. Corners are darker, and open surfaces do not change, as today.
3. The occlusion of an object does not spread over its edge onto a surface far behind it, and a surface behind an object does not lose its own occlusion next to the edge.
4. No pattern of single pixels or blocks is visible on a plain surface.
5. It works for pictures with odd sizes and with a render scale.
6. The quality levels differ in time and in the number of samples, and none is slower than it was before.

## Verification

Picture tests are in `crates/vibe-engine/tests/render_features/ambient_occlusion.rs`.

| Criterion | Test |
|---|---|
| 1 | Measured on an Apple M5 on 2026-12-03: 0.96 ms, including about 0.2 ms for measuring the pass on its own. With the new method of 2026-12-04, the same measurement gives 1.4 ms, so the limit is **not kept**, and the requirement is not verified any more |
| 2 | `ssao_darkens_corners_but_not_open_floor` in `render_features/post_processing.rs` |
| 3 | `occlusion_does_not_spread_over_edges` and `a_surface_keeps_its_occlusion_next_to_an_object_in_front_of_it` |
| 4 | `occlusion_has_no_visible_pattern` |
| 5 | `occlusion_works_at_any_size` |
| 6 | `higher_levels_look_at_more_places` in `crates/vibe-renderer/src/ssao/tests.rs` for the samples. Measured on an Apple M5 at 1920×1080: `Low`, `Medium` and `High` add 0.7, 0.8 and 1.3 ms to a frame, and 1.1, 3.0 and 7.0 ms before |

## Notes

The time cannot be checked by CI, which has no real GPU. Other machines have other times; the ratio to the time before is what carries over.
