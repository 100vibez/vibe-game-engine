# REQ-RND-017: Ambient occlusion costs little

| Field | Value |
|---|---|
| ID | REQ-RND-017 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
| Source | Measurements in issue #100 |
| Crates | `vibe-renderer` |

## Requirement

At its default quality, screen-space ambient occlusion SHALL take at most 1.2 ms of GPU time in the base scene of Intel Sponza at 1920×1080 on an Apple M5, without visible errors at edges.

## Rationale

The pass takes about 4.3 ms, a fifth of the frame. It looks at 32 samples for every pixel of the picture, and then blurs the full picture four times (`render` and `apply_blur` in `crates/vibe-renderer/src/ssao.rs`). Ambient occlusion is soft, so it does not need the full resolution. With half the resolution, 16 samples and half of the blurring, a scratch test took 0.9 ms. That test did not look at the picture.

## Acceptance criteria

1. The time is kept, measured as the requirement says.
2. Corners are darker, and open surfaces do not change, as today.
3. The occlusion of an object does not spread over its edge onto a surface far behind it, and a surface behind an object does not lose its own occlusion next to the edge.
4. No pattern of single pixels or blocks is visible on a plain surface.
5. It works for pictures with odd sizes and with a render scale.
6. The quality levels differ in time and in the number of samples, and none is slower than it was before.

## Verification

Criterion 1 by measuring on an Apple M5, with the method of issue #100 until REQ-RND-014 is there. Criterion 2 by the existing test `ssao_darkens_corners_but_not_open_floor`. Criteria 3 to 5 by rendering feature tests. Criterion 6 by measuring and by a unit test on the settings.

## Notes

The time cannot be checked by CI, which has no real GPU. Other machines have other times; the ratio to the time before is what carries over.
