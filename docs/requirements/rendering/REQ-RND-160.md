# REQ-RND-160: A surface can stand for more air than its distance says

| Field | Value |
|---|---|
| ID | REQ-RND-160 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1681, the backings of the second route of the drive (#1589) and the hill behind its weir |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A look of surfaces SHALL be able to carry the optical depth of air, for red, green and blue, that its surfaces stand for beyond their distance from the camera. The fog of the scene SHALL count that depth once, together with the fog of the distance and with the same light. A look SHALL be able to carry this air without lighting its surfaces in bands. A material names the look in a scene file, so an author sets the air of an object without code.

## Rationale

A backing of trees 25 m from the road stands for wood that is much deeper, and a hill behind a weir for the haze of a valley. Drawn with the fog of their distance they are too clear and too dark, and they read as the boards they are. The route was built with painted backings that send out their own light instead; they hold for one sun, do not follow the fog, and three forms of them failed on the hill. The air of the route (REQ-RND-159) is measured, so what a backing lacks is a number: the depth of the air that it stands for.

No object can say a number to the pass that lights all pixels at once, because the G-buffer is full. The row of its look already gets there (ADR-0218).

## Acceptance criteria

1. A grey wall 30 m from the camera whose material names a look with the air (0.3, 0.2, 0.1), in unlit fog of a curve that has the depth (0.2, 0.4, 0.8) at 30 m: the middle of the picture before tone mapping is `wall × exp(-depth) + colour × (1 - exp(-depth))` with the depth (0.5, 0.6, 0.9), within 1 %, and differs from the picture of the wall without that look by more than 0.02. This holds in both ways to light surfaces.
2. With the wall at 5 m, where that curve has no depth, the middle is that of the air of the look alone, within 1 %.
3. In fog with a second colour, with the sun behind the camera, the wall is seen through its second air (0.05, 0.15, 0.25) added to the second depth of the curve, with the second colour, within 1 %; towards the sun, through its first.
4. In exponential fog of density 0.01 and in linear fog half way between its two distances, the wall is seen through the fog of its distance and its air: the optical depths add, within 1 %.
5. Without fog a look with air changes no pixel; and a look that is told to have no bands lights its surfaces as surfaces that name no look are lit, exactly.
6. A scene file names the air of a look as `air` with `depth` and, where it differs away from the sun, `away`, and the switch as `bands`. A look without them reads as before: it has bands and no air. A depth below 0 is read as 0.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_160_a_surface_stands_for_more_air_than_its_distance_says` in `crates/vibe-engine/tests/render_features/air_of_a_look.rs`; for the glow of a lamp beside the picture (REQ-RND-106), `req_rnd_160_the_air_of_a_look_hides_a_lamp_beside_the_picture_as_it_does_inside` in `crates/vibe-engine/tests/render_features/glow_at_the_edge/air.rs` |
| 2 | `req_rnd_160_the_air_counts_where_the_fog_of_the_distance_is_none` |
| 3 | `req_rnd_160_the_air_has_a_second_depth_away_from_the_sun`; that fog of one colour does not read the second air, `req_rnd_160_a_probe_stays_at_rest_when_air_away_from_the_sun_changes_in_fog_of_one_colour` in `crates/vibe-engine/tests/render_features/reflection_probes/air.rs` |
| 4 | `req_rnd_160_the_air_is_added_in_every_mode_of_the_fog` |
| 5 | `req_rnd_160_a_frame_in_which_no_look_says_anything_has_the_shader_of_no_look` in `crates/vibe-engine/src/render/state/shader_making/tests/looks.rs`; `req_rnd_160_without_fog_there_is_no_air_and_no_bands_is_no_look`, `req_rnd_160_without_fog_a_look_with_air_is_the_same_look_without_it`, `req_rnd_160_a_name_without_its_look_keeps_the_occlusion_of_a_material`, `req_rnd_160_a_look_without_bands_keeps_an_occlusion_of_none`, `req_rnd_160_a_look_without_bands_keeps_every_occlusion_of_a_material`, `req_rnd_160_air_away_from_the_sun_that_the_fog_does_not_read_changes_no_pixel`; `req_rnd_160_a_look_without_bands_has_the_row_of_no_look_and_its_air` in `crates/vibe-renderer/src/look.rs`; `req_rnd_160_a_look_without_bands_is_left_out_while_its_air_does_not_count` and `req_rnd_160_air_that_the_fog_does_not_read_is_not_in_effect` in `crates/vibe-renderer/src/look/in_effect.rs`; for a reflection probe at rest, `req_rnd_160_a_probe_stays_at_rest_when_the_air_of_a_look_changes_without_fog` in `crates/vibe-engine/tests/render_features/reflection_probes/air.rs` and `req_rnd_160_the_version_of_the_air_leaves_out_air_of_a_look_that_the_fog_does_not_read` in `crates/vibe-engine/src/render/extraction/buffers/air.rs` |
| 6 | `req_rnd_160_a_scene_file_names_the_air_and_an_older_look_reads_as_before`, `req_rnd_160_the_air_of_a_look_stands_in_its_row` |

## Notes

**Levels of hardware (#1585).** The same at every level: two groups of four numbers more in a row of the table of looks, one for the air towards the sun and one for the air away from it (32 bytes of the 128 of a row, 512 of the 2,048 of the table), and one addition in the fog of a pixel, two where the fog has a second colour. No picture, no pass.

**How many.** A scene holds 15 named looks, and a look with air is one of them (ADR-0229 says what that costs). Objects that stand for the same air share a look.

**The occlusion of a material that names a look.** Where all pixels are lit at once, the row of a look stands beside the occlusion of the material in one number (ADR-0218). The number keeps the occlusion in the steps of its row and not below 1/128; for a look of bands this is as it was before looks had air. A look without bands is left out of the number while it has nothing to say to that pass: without fog, and in fog while its air is 0. Its material then keeps its occlusion to the last bit, as a material that names no look does. Criterion 5 is tested so, with a material without an occlusion texture and with textures of 0, 1 and 128 of 255. A look without bands stands in the number, with the steps of its row and not below 1/128, in two cases: in fog when it has air, where its pixels differ from those of no look by that air; and in a scene whose look for materials that name none has bands, or air that counts, because a pixel without a row is lit as that look.

**One shader and not two that do the same sums.** A frame in which no look says anything (no look has bands, and no air counts, as without fog) is drawn with the shader of a scene without looks. It was drawn with the shader that reads looks before, and on an Apple M5 ten pixels of 129,600 then differed by one step of the picture (2 to the power of -9): the compiler may round a product and a sum in one step or in two, and need not choose the same in two shaders.

**A pause when the fog comes on.** Where all looks of a scene have air and none has bands, the shader changes with the fog, and the frame of the change waits for it: 0.68 s the first time and about 30 ms at every later switch, on or off, where a frame takes 4.3 ms (release build, 1920 by 1080, a desktop card of 2019, one run, a scene of one wall). A game whose fog comes in on a drive, as at the mouth of a tunnel, would meet it. It does not when the fog is on from the start with the depth 0 and its depth is what changes: then no frame made a shader. A look with bands in the scene, too, keeps the one shader. The same change happens where the air of all looks goes from 0 to more in fog that is on; keep a little of it there. The log warns, once, of a pass that a frame in the midst of play has to wait for. That both shaders are made while the scene loads is issue #1742.

**What has no air of its own.** Sprites, text in the world and level water name no look. Away from the sun the second air counts in fog that has a second colour; in the other modes of the fog the first air counts in every direction.

**How to find the number.** For a backing with the light `B` where the air is clear, a target light `C` and the light of the air `F`, the part that has to be lost is `(C - B) / (F - B)` for each colour; the depth for the look is what that needs beyond the depth of the distance. The self-lit stand-in of a painted backing is taken off for this.

The air of a look can change while a scene runs. A reflection probe that is at rest is drawn again when the table of the looks changes (`req_rnd_160_a_probe_at_rest_is_drawn_again_when_the_air_of_a_look_changes` in `crates/vibe-engine/tests/render_features/reflection_probes/air.rs`).

The editor keeps the air that a scene file gives a look. It has no rows for looks.
