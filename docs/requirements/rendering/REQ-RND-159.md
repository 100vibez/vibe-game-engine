# REQ-RND-159: The fog of a scene can follow a curve of optical depth by distance, for each colour, with a second colour away from the sun

| Field | Value |
|---|---|
| ID | REQ-RND-159 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1681, the air of the second route of the drive (#1589), measured against the sheets of its design |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene`, `vibe-editor` |

## Requirement

The fog of a scene SHALL have a mode in which the scene gives the optical depth of the fog for red, green and blue at distances from the camera, as knots of a curve. Between two knots the depth SHALL be straight between theirs; it SHALL be 0 at the camera and go on with the last slope beyond the last knot. The curve MAY carry a second colour and a second depth at each knot for what is seen away from the sun; between two angles to the sun the results of the two SHALL be blended. A setting of the fog SHALL say whether the sky is seen through it, in every mode; by default it is, as before.

## Rationale

The fog had one density for all colours and three fixed curves by distance. The air of an outdoor route is not of that kind: measured on the sheets of the route, its optical depth grows by 0.0002 for a metre near the camera and by 0.0038 for a metre beyond 125 m, and red, green and blue are lost at different rates. Fitted to the 17 distances of those sheets, exponential fog misses what comes through by 0.11 to 0.14 at 312 m and exponential squared fog by 0.03 to 0.10, where the design allows 0.02. A density for each colour alone leaves 0.10 to 0.14.

The same sheets give the air one colour towards the low sun and another away from it. Lit fog cannot make that pair: its light from the sky is one mean for all directions, so the three colours rise together towards the sun or not at all (measured for three colours of the sun and four lobes, in issue #1681). So the two colours are numbers of the scene.

The colours of the air on those sheets are those of the low sky in the two directions, and the sky itself is to stay as it is. The fog was always laid over the sky as well (REQ-RND-078), which is right for fog and wrong for this air.

## Acceptance criteria

1. A grey wall that fills the view, with a lamp before it, in unlit fog of a curve with the knots 10 m (no depth), 30 m (0.2, 0.4, 0.8) and 70 m (0.6, 0.8, 1.0): with the wall at 30 m the middle of the picture before tone mapping is `wall × exp(-depth) + colour × (1 - exp(-depth))` for each colour with the depth of that knot, within 1 %; with the wall at 50 m, with the depth (0.4, 0.6, 0.9). This holds in both ways to light surfaces.
2. With the wall at 5 m, where that curve has no depth, every pixel equals that of the scene without fog, exactly.
3. The depth is 0 at the camera and rises straight to the first knot: with a first knot at 40 m (0.3, 0.5, 0.7) and the wall at 20 m the depth is (0.15, 0.25, 0.35), within 1 %. Beyond the last knot the last slope goes on: with the wall at 110 m the curve of criterion 1 gives (1.0, 1.2, 1.2). A curve of one knot is therefore fog of one density for each colour. The density, the height falloff, the base height, the clear distance and the two distances of linear fog change no pixel of a picture in this mode.
4. With a second colour, and a sun whose direction is at an angle to the ray of the middle of the picture: at 0° and 30° the middle is that of the first colour and depth, at 130° and 180° that of the second colour and depth, each within 1 %; at 80° it is the two results blended by the smooth step of the cosine of the angle between the cosines of 130° and 30°, within 1 %, and differs from both by more than 0.02. The two angles are settings, 30° and 130° by default.
5. Without a second colour the fog is that of the first colour and depth in every direction, whatever the knots say for the other; so it is with a second colour in a scene without a sun.
6. Lit, the fog of a curve has the light of lit exponential fog of the same depth, within 1 %, seen at 20° and at 150° from the sun: its colours are then albedos.
7. With the setting that leaves the sky alone, the pixels of the sky equal those of the scene without fog, exactly, in every mode; objects keep their fog. The sky that still level water mirrors gets no fog on its way to the water. The water is an object and keeps the fog of the way from the camera to it, so the image of the sky is seen through that fog and no more: its pixel is not that of the scene without fog. By default the sky is seen through the fog and every picture is as before (REQ-RND-078 is not changed).
8. A scene file names the mode as `Curve`, the knots as `curve.knots` with `distance` in metres, `depth` and, where it differs, `away`; the second colour as `curve.away` with `color`, `towards_until` and `away_from` in degrees; and the setting for the sky as `over_sky`. A file without them reads as before. Of knots at the same distance the later one of the file is read, with both of its depths. The shader reads the 24 nearest knots, the one at the camera among them; more are left out with a message in the log.
9. A scene that has this fog under the built-in sky with the air of the sky model switched on gets one message in the log that says so: the two airs lie over each other, and the scene has to switch the air of the sky model off or fit its curve with it.
10. With the fog as it was, every picture is the same as before.
11. The editor offers the mode among the others. For it the inspector shows the rows that the mode reads (no density, no clear distance, no height), and in every mode a row for whether the sky is seen through the fog. It keeps the knots that a scene file has; it has no rows for them.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_159_the_fog_of_a_distance_is_that_of_the_curve_for_each_colour` in `crates/vibe-engine/tests/render_features/fog_curve.rs`; for the glow of the sun beside the picture (REQ-RND-111), `req_rnd_159_fog_that_takes_the_red_of_the_sun_leaves_its_glow_beside_the_picture` in `crates/vibe-engine/tests/render_features/glow_at_the_edge/air.rs` |
| 2 | `req_rnd_159_where_the_curve_has_no_depth_the_light_is_as_without_fog` |
| 3 | `req_rnd_159_the_curve_rises_from_the_camera_and_goes_on_beyond_its_last_knot`, `req_rnd_159_the_other_numbers_of_the_fog_play_no_part_in_a_curve`; `req_rnd_159_the_curve_begins_at_the_camera_without_depth` in `crates/vibe-renderer/src/fog/tests/curve.rs` |
| 4 | `req_rnd_159_the_fog_away_from_the_sun_has_its_own_colour_and_depth`; `req_rnd_159_the_second_colour_and_its_angles_reach_the_shader`, `req_rnd_159_angles_that_are_the_wrong_way_round_keep_the_step_rising` |
| 5 | `req_rnd_159_one_colour_or_no_sun_is_the_fog_towards_the_sun_everywhere` |
| 6 | `req_rnd_159_lit_fog_of_a_curve_has_the_light_of_other_lit_fog` |
| 7 | `req_rnd_159_the_sky_can_be_left_as_it_is` in `crates/vibe-engine/tests/render_features/fog_curve/sky.rs`, in fog of a curve and in exponential fog. For the sky in still water, `req_rnd_159_the_sky_in_still_water_is_left_as_it_is_too` is in exponential fog only, and its pixel is not that of the scene without fog: the water keeps the fog of the 15.5 m between it and the camera, and the test finds that fog and no more on the image. `req_rnd_159_the_sky_in_still_water_is_seen_through_a_curve_once` is in fog of a curve, on smooth water: seen through the fog, the image has the depth of the whole way, counted once across the water; left alone, the depth at the water. Linear and exponential squared fog are in none of the three. `req_rnd_159_whether_the_sky_is_seen_through_the_fog_reaches_the_shader` |
| 8 | `req_rnd_159_a_scene_file_names_the_curve_and_an_older_file_reads_as_before`, `req_rnd_159_the_knots_reach_the_shader_in_the_order_of_their_distances`, `req_rnd_159_of_more_knots_than_the_shader_reads_the_nearest_are_kept`, `req_rnd_159_of_knots_at_one_distance_the_later_one_is_read`, `req_rnd_159_knots_at_one_distance_take_one_place_of_those_that_the_shader_reads`, `req_rnd_159_knots_that_are_left_out_are_said_once_for_a_curve`; `req_rnd_159_two_knots_at_one_distance_are_the_later_one` in `crates/vibe-engine/tests/render_features/fog_curve.rs` |
| 9 | `req_rnd_159_two_airs_over_each_other_are_said_once` and `req_rnd_159_other_fog_under_the_air_of_the_sky_is_not_two_airs` in `crates/vibe-engine/src/render/state/sky/two_airs.rs`; that the frame gives the message, by inspection of `SceneSky::give_to` |
| 10 | `scripts/same_pictures.sh` against `develop`, reported in the pull request; for the occlusion of a material beside a look of bands, which no picture of that set holds, `req_rnd_159_a_look_of_bands_shows_the_occlusion_of_its_material_as_before` in `crates/vibe-engine/tests/render_features/air_of_a_look.rs` |
| 11 | `req_rnd_159_the_fog_shows_the_rows_that_its_falloff_reads` in `crates/vibe-editor/src/shell/inspector/environment/parts.rs`; the mode among the choices, by inspection of the fog's entry in `crates/vibe-scene/src/registry/described.rs` |

## Notes

**Levels of hardware (#1585).** The curve is the same at every level: it is arithmetic in the shaders that already apply the fog, reads no texture and adds no pass. The shader finds the depth of the curve twice for a place: at the beginning of the way and at the place. Each time it looks for the two knots around the distance, in at most 22 steps, each a read of a knot from the fog's block and a comparison of its distance; then it reads the two knots and takes one exponential of three numbers, or reads four and takes two where the fog has a second colour. On a way that begins at the camera the first search ends at its first step, so a place is at most 23 comparisons of a distance; on a way that begins later, as behind level water, at most 44. With a second colour it is four exponentials of three numbers in both cases, two without. These numbers are counted in the shader (`fog.wgsl`, `fog_by_curve` and `fog_with_more`), not measured. Measured on an RTX 2080 SUPER with a trial of 17 knots and two colours, on the grey model of the route: no difference to a frame without fog at 1920 × 1080 in the lowest, the middle and the high settings, and about 0.06 ms at 2560 × 1440 in the lowest, near what the measurement can tell apart (issue #1681). **A phone was not measured.** The number of knots is data of the scene, so a level that needs fewer gets them from the scene without another shader. Computed on the sheets of the route: with 10 of its 17 knots the worst error at the knots is 0.008 in what comes through and 0.004 in what is added, inside the 0.02 and 0.005 that the design allows; with 8 it is 0.019 and 0.013.

**The air of the sky model.** Under the built-in sky that air takes 0.7 to 0.9 % at 100 m and 2.0 to 2.9 % at 312 m and adds 0.5 % and 1.7 to 1.9 % of the light of the low sky (measured, issue #1681). That is of the size of a whole curve for open air, hence criterion 9. Under a sky from a picture the air of the sky model lets everything through.

**Light in the air.** Lamps and the shadows of the sun in the air (REQ-RND-094) need exponential fog and add nothing to the fog of a curve, as they add nothing to linear and to exponential squared fog. Issue #1681 names that as its next step. The defects #1511 and #1514 of light in the air are not touched.

**What the numbers mean.** Unlit, the colours are the light of the fog as the camera shows it before tone mapping, as for the other modes. A design that gives colours as they are displayed has to fit them through the tone mapping of the scene.

**A way that begins later.** Behind the surface of level water the way through the fog begins at the water; the curve counts from the camera there too, as the clear distance does (REQ-RND-151).

The curve of a scene can change while it runs: a game that blends two profiles along a route writes the blended knots into the settings of the fog. A reflection probe that is at rest is drawn again when the fog that is drawn changes, and rests after that (`req_rnd_159_a_probe_at_rest_is_drawn_again_when_the_curve_of_the_fog_changes` in `crates/vibe-engine/tests/render_features/reflection_probes/air.rs`; `req_rnd_159_the_version_of_the_air_follows_the_fog_and_the_looks_and_not_their_light` in `crates/vibe-engine/src/render/extraction/buffers.rs`). It stays at rest when only numbers change that the mode of the fog does not read, as the density under a curve (`req_rnd_159_a_probe_stays_at_rest_when_numbers_that_the_curve_ignores_change` in the same file of tests; `req_rnd_159_the_version_of_the_air_leaves_out_what_the_mode_of_the_fog_ignores`; what each mode reads, in `crates/vibe-renderer/src/fog/tests/in_effect.rs`). Rows for the knots in the editor are not part of this requirement.
