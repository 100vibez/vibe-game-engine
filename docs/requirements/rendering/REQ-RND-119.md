# REQ-RND-119: A scene chooses its tone curve

| Field | Value |
|---|---|
| ID | REQ-RND-119 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1336 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

A scene SHALL be able to choose a tone curve in place of that of its project. A scene that chooses none SHALL have the curve of its project. One of the curves SHALL bring bright warm light towards white with less than half of the turn of hue that the default of a new project gives it.

## Rationale

The tone curve was a choice of the project alone. The default of a new project bends red, green and blue each by itself, so an orange lamp turns yellow where it is bright: by 27 degrees at its own light and by 38 at four times that. A night street lit by lamps needs another curve than a garden in the sun, and both can be scenes of one game.

## Acceptance criteria

1. A scene without the setting, a scene whose grading names no curve, and a scene that says `AsProject` have the picture of before in every byte. A scene file that leaves the value out reads as `AsProject`.
2. A scene that names a curve has, in every byte, the picture of a project with that curve, whatever curve its own project has.
3. With `AgX`, the hue of a street lamp (0.88, 0.41, 0.128), an orange lamp (1, 0.37, 0.08) and fire (1, 0.25, 0.02) turns by less than 15 degrees of Oklab up to four times their light and by less than 20 at eight times. That is less than half of the turn with `ACES`, which is more than 20 degrees at each of these. An orange lamp that grows in quarter stops from 1/64 of its light to eight times gets darker in no channel and takes no step above 12 of 255. Grey stays grey within 1 of 255.
4. The value survives saving and loading. A name that is no curve is reported. A change while the game runs is in the next frame, without a new pipeline.
5. The Environment pane of the editor has the choice as the row Tone Curve of Color Grading, and each change there is one undo step.
6. A debug view keeps the curve of the project.

## Verification

| Criterion | How |
|---|---|
| 1 to 4, 6 | The `req_rnd_119_*` cases in `crates/vibe-engine/tests/render_features/scene_tone_curve.rs`, on the GPU |
| 1, 4 | Also `req_rnd_119_*` in `crates/vibe-renderer/src/grading/tests.rs` and in `crates/vibe-engine/src/scene_settings/tests.rs` (reading, an edit, a wrong name) |
| 5 | `req_rnd_119_*` in `crates/vibe-editor/tests/environment/grade.rs` (the row, undo, saving and loading); the choices in `crates/vibe-scene/src/registry/described.rs` and their words in `crates/vibe-editor/src/shell/inspector/words.rs` |

## Notes

[ADR-0197](../../decisions/ADR-0197-a-scene-chooses-its-tone-curve.md) has the comparison, the numbers for each kind of scene, and the limits.
