# REQ-RND-108: The picture gets noise before it is rounded to the steps of its target

| Field | Value |
|---|---|
| ID | REQ-RND-108 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1350, tracker #1092 |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

Before the picture is rounded to the steps of its target, it SHALL get noise of one step to each side, so that a colour that changes slowly shows no bands. The mean of a colour SHALL stay the colour, and black and white SHALL stay what they are. A project SHALL choose between no noise, a pattern that is the same in every frame, and a new pattern in every frame, and a scene SHALL be able to choose another for itself. Without a choice the picture SHALL have the pattern that is the same in every frame, except in the ready configuration for 2D games, which SHALL have no noise. The editor SHALL offer both choices.

This noise is called dithering, and the settings have that name.

## Rationale

A target of 8 bits has 255 steps from black to white. On a dark wall away from a lamp, in a night sky or in the glow around a lamp the colour crosses only a few of them over hundreds of pixels, and each crossing shows as the edge of a band. The bands are a fault of the rounding and not of the light: the picture before the rounding has none. Noise before the rounding trades them for a fine pattern that is one step high, which an eye takes for the colour between the steps.

Measured on the night street of the stability tool at 2560 × 1440, a dark house wall (values 5 to 33 of 255) kept 0.171 of a step of its rounding in the mean of 13 × 13 pixels, with 0.50 at the worst place. A lit room with textures kept 0.03 to 0.04 and has no bands: the noise is for the dark and the plain.

## Acceptance criteria

1. On a dark wall whose colours change by 3 to 5 steps over 512 pixels, what is left of the rounding in the mean of 13 × 13 pixels is below 0.02 of a step with the noise, as the root of the mean square over the picture. Without the noise it is above 0.15.
2. The mean of a grey over 64 × 64 pixels is within 0.02 of a step of the grey, for greys from black to white, also those within a step of black and of white. Black is black and white is white in every pixel, also where the light is brighter than white.
3. With the pattern that stays, a picture that does not change has the same bytes in every frame. With a new pattern in every frame, more than a quarter of the pixels of such a picture change from one frame to the next, and each frame meets criteria 1 and 2.
4. A target that encodes on write and a target that does not, as the surface of a browser, hold the same bytes.
5. A target of 10 bits gets noise of its own steps: criterion 1 holds in them, and no pixel is further than a step and a half of 10 bits from its colour. A target of floats gets none and holds the same bits with every choice.
6. The choice of a project is `dithering` in its render settings, with the values `Off`, `Still` and `NewEachFrame`; a file without it has `Still`, also the file of a 2D project. A scene chooses with `dithering` of its `SceneFilm`, which has these three values and `AsProject`; a scene without a film, or with a film that does not name it, has `AsProject`, the choice of its project. The values of a debug view have no noise.
7. The ready configuration for 2D games has no noise, so that a colour reaches the screen with the bytes of its picture ([REQ-RND-043](REQ-RND-043.md)). A 2D game that wants the noise chooses it as every other game does.
8. The picture is rounded once, by the pass that writes the display, and gets the noise there. Where a pass follows tone mapping (fast smoothing, or the copy of a picture that a feature of the game drew into), the picture between the two holds light as floats, without noise and without rounding. A picture without an edge to smooth is then the one that tone mapping alone writes, as far as floats of 16 bits hold it: no pixel differs by more than one step, the mean of a colour moves by at most 0.1 of a step, at most 1 pixel in 10 differs in any part of the picture, and at most 1 in 100 on a dark wall.
9. With no noise, tone mapping writes what it wrote before this requirement.
10. In the editor, the row Dithering of the Project Settings shows and changes the choice of the project, and writes it to the file of the render settings at once. The row Dithering of the film in the Environment pane shows and changes the choice of the scene, as one undo step for each change.
11. Red, green and blue of a pixel get the same noise: a grey is grey in every pixel, between two steps too.
12. Where the picture itself changes a little from frame to frame, as the glow of small still lamps under temporal smoothing, the pattern that stays adds no change of its own: over 64 frames the mean change of the mean of 8 × 8 pixels is at most 1.1 times that without noise, and the largest such change is at most 0.1 of a step above that without noise.
13. On a machine that does no other work, it adds at most 0.05 ms to tone mapping at 2560 × 1440 on an RTX 2080 SUPER where temporal smoothing is on, and at most 0.06 ms where no smoothing is.

## Verification

| Criterion | How |
|---|---|
| 1 to 5, 11 | The `req_rnd_108_*` cases in `crates/vibe-renderer/src/rounding/tests/pictures.rs`, drawn by the tone mapping pass on the GPU |
| 1, 2 | Also the numbers of the tile, and that the kept bytes are those that the method gives: `req_rnd_108_*` in `crates/vibe-renderer/src/rounding/mask/tests.rs` and `mask/tests/construction.rs` |
| 3, 6, 7, 8 | The `req_rnd_108_*` cases in `crates/vibe-engine/tests/render_features/dithering.rs`, through the whole renderer |
| 8 | Also `req_rnd_108_*` in `crates/vibe-renderer/src/rounding/tests/last_pass.rs`, drawn by tone mapping and the pass after it, with and without a tone curve and on both kinds of target; a feature of the game after tone mapping in `crates/vibe-engine/tests/render_features/game_features.rs` |
| 5, 6 | Also `req_rnd_108_*` in `crates/vibe-renderer/src/rounding/tests.rs` (the steps of each kind of target, the choice of a project) and in `crates/vibe-renderer/src/film/tests.rs` (the file of a scene) |
| 7 | Also the cases of REQ-RND-043, REQ-RND-044, REQ-RND-051 and REQ-RND-064 that compare the bytes of a picture's file in the 2D configuration |
| 11 | Also `req_rnd_044_what_is_below_transparent_pixels_does_not_show_at_an_edge` in `crates/vibe-engine/tests/render_features/sprites/place.rs`, which finds no colour at the soft edge of a white sprite with the noise on |
| 9 | The tests that compare exact colours turn the noise off and pass as before; see the notes |
| 12 | `req_rnd_108_the_still_pattern_adds_no_change_between_frames_to_a_glow_that_changes` in `crates/vibe-engine/tests/render_features/dithering/between_frames.rs`, which also shows that the measure sees a pattern that changes |
| 13 | Measured by hand; the numbers, their parts and the method are in the decision record |
| 10 | `req_rnd_108_*` in `crates/vibe-editor/tests/project_settings.rs` and in `crates/vibe-editor/tests/environment/film.rs`; the choices that the pane offers are those that `vibe-scene` describes (`registry/described.rs`) |

## Notes

[ADR-0188](../../decisions/ADR-0188-noise-before-the-rounding.md) has the method, the measurements, the cost and the limits.

Triangular noise also moves a colour that is exactly on a step, in a quarter of the pixels. A picture of a 2D game holds such colours and nothing else, and has no bands to hide; that is why its configuration has no noise.

A test whose subject is an exact colour, or how much a picture changes when the camera moves by part of a pixel, turns the noise off in its configuration and says why in one line. No test suite turns it off as a whole.

The limit of criterion 13 is the measured time, not the 0.02 ms that was set before the work: the rounding in the shader alone takes 0.014 ms and the read of the tile 0.02 to 0.027 ms. A lattice computed in the shader would take 0.028 ms in all, and was measured and rejected for the single strong wave in its error (the decision record).

The test of the glow of still lamps (REQ-RND-103, criterion 2) measures with dithering off: its limit of half a step is a limit on the picture as plain rounding stores it, and the glow changes by about that much with or without the noise (#1516). Criterion 12 is the limit on what the noise adds there.

The film grain that fast smoothing adds after the rounding is a matter of its own (#1452).
