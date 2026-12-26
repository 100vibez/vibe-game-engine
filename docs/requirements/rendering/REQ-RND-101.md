# REQ-RND-101: A scene has film grain and a vignette

| Field | Value |
|---|---|
| ID | REQ-RND-101 |
| Area | Rendering |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1351 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

A scene SHALL set the strength and the size of a film grain, and the strength of the darkening that a lens has towards the corners. The grain SHALL be the same part of the picture at every height and SHALL keep the brightness. Both SHALL be off by default, and SHALL then change nothing and cost nothing.

## Rationale

A drawn picture is perfectly even: a clear sky has no texture at all, and the corners are as bright as the middle. Pictures from a camera have neither property. Authors who want the look of a film had no way to it.

## Acceptance criteria

1. With the defaults, and with values that are not numbers or below 0, the picture has the same bytes as without the setting, and there is no more pipeline. The values of a debug view stay as they are.
2. The vignette leaves the fourth power of the cosine of the angle to the middle of the view, to the power of its strength: within 1 % on average and 0.012 of the light at any pixel, at fields of view of 40, 60 and 75 degrees. A camera without perspective has that of 40 degrees. No hue turns.
3. The grain moves the mean of a grey by less than 0.25 of 255. Black and white have none, and middle grey has the most: a spread of 14 to 17 of 255 at full strength.
4. Neighbouring pixels are as alike as the size of the grain asks for at 540, 1080, 1201 and 1440 lines. No column or row has more or less grain, no edge of a block shows, and no part shows twice.
5. The pattern changes 24 times a second with the time of the game, and is the same for the same time.
6. The grain is the same with and without fast smoothing, with temporal smoothing, with local exposure and at half the render scale. The free view of the editor has the film of the scene, with the vignette of its own field of view.
7. Menus and texts on the screen have neither.
8. The values survive saving and loading, show in the Environment pane of the editor, and each change there is one undo step. A change while the game runs is in the next frame.
9. When the height of the picture changes, each frame has grain, and after four frames it has the size for the new height. A picture that has settled (REQ-RND-053) has the right one.
10. The grain is added before the picture is rounded to the steps of the display, whichever pass writes the display. With fast smoothing, or with a feature of the game after tone mapping, a grained picture without edges is the one without them, but for the pixels that [REQ-RND-108](REQ-RND-108.md) (criterion 8) allows.

## Verification

| Criterion | How |
|---|---|
| 1 to 7, 9 | The `req_rnd_101_*` cases in `crates/vibe-engine/tests/render_features/scene_film/`, on the GPU |
| 1, 4, 5 | Also the unit tests in `crates/vibe-renderer/src/film/` |
| 6 | The view of the editor: `req_rnd_101_*` in `crates/vibe-engine/src/render/extraction/parallax/tests.rs` |
| 8 | `req_rnd_101_*` in `crates/vibe-engine/src/scene_settings/tests.rs` (reading), and in `crates/vibe-editor/tests/environment/film.rs` (the editor, saving and loading) |
| 9 | Also `req_rnd_101_*` in `crates/vibe-engine/tests/render_features/settling.rs` |
| 10 | `req_rnd_101_*` in `crates/vibe-renderer/src/rounding/tests/last_pass.rs` (tone mapping and the last pass) and in `crates/vibe-engine/tests/render_features/scene_film/grain.rs`; the feature of a game in `crates/vibe-engine/tests/render_features/game_features.rs` |

## Notes

[ADR-0180](../../decisions/ADR-0180-film-grain-and-vignette.md) has the method, the measured costs and the limits.
