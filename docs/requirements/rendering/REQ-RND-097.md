# REQ-RND-097: A scene sets how strong and how wide its bloom is

| Field | Value |
|---|---|
| ID | REQ-RND-097 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1337 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

A scene SHALL set the part of the light that bloom spreads and how far the glow reaches, both in percent, and the glow SHALL reach equally far in the picture at every resolution and SHALL have all the light of small lamps in it.

## Rationale

A night street and a clean white room need different glows, and a scene could only have the bloom of its project. The glow was five levels of pixels: 4.5 % of the height wide at 1080 lines and 3.4 % at 1440, so a scene looked different on another display. A weighting against flicker took most of the light of small lamps out of the glow.

## Acceptance criteria

1. Nine tenths of the glow of a small lamp are nearer to it than the width that is set, within 5 %, at 1080 and at 1440 lines, for widths of 2.25, 4.5 and 9 % of the height.
2. In the first frame of a picture, the glow of a bulb of two pixels has the light that the bulb really has, within 1 %, wherever it is between the pixels. That is its light in a picture without temporal smoothing.
3. With temporal smoothing this holds at any brightness. For the frames after the first, and in motion, [REQ-RND-103](REQ-RND-103.md) has the limits.
4. Without temporal smoothing, a glint of eight pixels and 4000 times white gives less than a tenth of its light to the glow.
5. At a strength of 0, set by the game or by the scene, there is no pass for bloom.
6. A scene's strength and width take the place of the project's where the project has bloom on. They survive saving and loading, show in the Environment pane of the editor, and a change while the game runs is in the next frame without a new pipeline.

## Verification

| Criterion | How |
|---|---|
| 1 to 6 | The `req_rnd_097_*` cases in `crates/vibe-engine/tests/render_features/scene_bloom.rs`, on the GPU |
| 1 | Also the unit tests of the weights in `crates/vibe-renderer/src/bloom/tests.rs` |
| 6 | `req_rnd_097_*` in `crates/vibe-engine/src/scene_settings/tests.rs` (reading), and in `crates/vibe-editor/tests/environment/bloom.rs` (the editor, saving and loading) |

## Notes

[ADR-0177](../../decisions/ADR-0177-bloom-of-a-scene.md) has the method, the measured costs and the limits.

Until 25 December 2026, criteria 2 and 3 compared the glow with the picture under the same smoothing. That picture had lost most of the light of the bulb (37 of 400), and the glow with it. [REQ-RND-103](REQ-RND-103.md) repairs the glow, and the criteria now name the light that is really there.

Until 26 December 2026, the test of criterion 4 took the light of the lamp from a picture of 8 bits. All pixels of the lamp have one value there, so the sum was 1.0056 of the true light on two GPUs and 0.9936 on the software driver of CI, and the test failed on that driver. It now compares with the light that the scene has: 64 pixels of 4000. The glow is 1.003 of it on an Apple M5 and on an RTX 2080 SUPER, and 1.005 on the software driver (#1388).
