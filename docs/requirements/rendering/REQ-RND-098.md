# REQ-RND-098: A scene sets the colours of its picture

| Field | Value |
|---|---|
| ID | REQ-RND-098 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1340 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

A scene SHALL set the colour temperature that becomes white, a tint, the contrast, the saturation, and a tint each for the dark, the middle and the bright parts of its picture. These SHALL work on the light before the tone curve, and SHALL change nothing at their defaults.

## Rationale

The colours of a picture came only from its lights, its materials and the tone curve. An author who wanted a cooler morning or a flatter fog had to change every lamp. Colour work after the tone curve cannot bring back light that the curve has cut off.

## Acceptance criteria

1. With the defaults, the picture has the same bytes as without the setting, and there is no more pipeline. A small step of any value from its default changes pure red, green and blue by at most 2 of 255.
2. The light of the chosen temperature becomes grey, with its channels within 3 % of each other, at 3000, 4500 and 9000 K.
3. Middle grey, 0.18 after the exposure, stays within 2 % at a contrast of 0.5 and of 1.5, at two exposures. Contrast keeps the hue.
4. With strong settings no channel goes below 0, for the green of an aurora and a deep orange. Saturation keeps the brightness within 3 %.
5. Black stays black under every tint.
6. Any value in a scene file, also 0, a negative or a huge one, gives a picture. Contrast stops growing 8 stops above middle grey.
7. The values survive saving and loading, show in the Environment pane of the editor, and each change there is one undo step. A change while the game runs is in the next frame without a new pipeline.

## Verification

| Criterion | How |
|---|---|
| 1 to 7 | The `req_rnd_098_*` cases in `crates/vibe-engine/tests/render_features/scene_grade.rs`, on the GPU |
| 1, 2, 6 | Also the unit tests in `crates/vibe-renderer/src/grading/tests.rs` |
| 7 | `req_rnd_098_*` in `crates/vibe-engine/src/scene_settings/tests.rs` (reading), and in `crates/vibe-editor/tests/environment/grade.rs` (the editor, saving and loading) |

## Notes

[ADR-0178](../../decisions/ADR-0178-colour-grading-of-a-scene.md) has the method, the measured costs and the limits.
