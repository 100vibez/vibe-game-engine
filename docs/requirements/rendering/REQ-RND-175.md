# REQ-RND-175: A material can be left out of the reflections of the screen

| Field | Value |
|---|---|
| ID | REQ-RND-175 |
| Area | Rendering |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1461: small leaves, and smooth rock beside a wet road |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-assets` |

## Requirement

A material SHALL be able to say that the reflections of the screen leave it out. No ray SHALL then be searched for its surface nor for its clear coat, and the surface SHALL look as it does in a frame without reflections of the screen: it keeps its gloss in the light of lamps and of the sun, and the reflection of the sky and of reflection probes. Its rays SHALL NOT be missing from any other surface: what stands beside it keeps its reflection, and other surfaces still mirror it. A material that says nothing SHALL be drawn as before. The highest level of quality SHALL search for every material. A model file SHALL be able to say it for each of its materials.

## Rationale

The search sends a ray from every pixel under the limit of roughness, however little of the reflection can be seen. Until now the only way to spare a surface was a roughness over the limit, which also takes its gloss. On smooth rock (roughness 0.31 to 0.47) beside a road that takes away much of its relief in a low sun.

A rule by the direction of a face was considered: walls are seldom wet. It would take the reflection from the side of a car, from glass and from the bodies of REQ-RND-153, criteria 7, 8 and 11, too. The author of a material knows better which surface can do without.

## Acceptance criteria

1. A metal floor of roughness 0.2 in front of a glowing wall, at the medium and at the high level: left out, it differs from the picture without reflections of the screen by at most 1 step of 255; not left out, by more than 40. The first holds too where a project sets the limit of roughness to 2 or 3, which no roughness reaches.
2. At the highest level the same floor looks the same whether it asks to be left out or not.
3. A glowing cube on that floor is mirrored by the floor as before when the cube is left out, to 1 step of 255, at the medium and at the high level.
4. A floor with a clear coat that is left out differs from the picture without reflections of the screen by at most 1 step of 255. So does one under a sun that the coat mirrors into the camera, on a floor that is level and on one that is banked by 1 and by 5 degrees. And so does the highlight of a very smooth coat that is not cut off at white, on a floor that is pitched by -3 to 20 degrees, where the last step of the normal shows.
5. A material of a glTF file with `"screen_reflections": false` in its `extras` is left out. Without it, and with `true`, it is not. A value that is no yes or no is reported and changes nothing. A pack keeps the choice, and a pack from before it is refused with the advice to build it again.
6. The choice comes back from the text of a scene and from the bytes of a pack, and a scene from before it has it off.
7. Of the floor of criterion 1 no ray hits anything when it is left out, and every ray does when it is not: at the medium and at the high level, with a limit of 2 and of 3, and for the coat of criterion 4. At the highest level every ray does in both cases.
8. A strip of metal 2 cm wide, less than two pixels, between two surfaces that are left out keeps its reflection, to 12 steps of 255, at the low and at the medium level, where one ray stands for four pixels. The surface between two such strips looks as without reflections of the screen, to 1 step.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_175_a_material_that_is_left_out_looks_as_without_the_screen` in `crates/vibe-engine/tests/render_features/reflections_left_out.rs`; `req_rnd_175_a_limit_that_nothing_reaches_leaves_a_material_out_too` there |
| 2 | `req_rnd_175_the_highest_level_leaves_nothing_out` |
| 3 | `req_rnd_175_a_body_that_is_left_out_is_still_mirrored` |
| 4 | `req_rnd_175_the_coat_of_a_material_is_left_out_with_it`; `req_rnd_175_the_highlight_on_a_banked_coat_stays_as_it_is`; `req_rnd_175_the_highlight_of_a_smooth_coat_keeps_the_last_step_of_the_normal`; `req_rnd_175_the_highlight_of_a_smooth_coat_stays_under_a_stronger_sun`; for every number that the G-buffer can hold `req_rnd_175_the_mark_takes_no_step_from_the_normal_beside_it` in `crates/vibe-renderer/src/ssr/mark_tests.rs` |
| 5 | `req_rnd_175_a_file_leaves_a_material_out_of_the_reflections_of_the_screen` in `crates/vibe-assets/src/gltf_loader/tests/screen_reflections.rs`; `req_rnd_175_a_value_that_is_no_yes_or_no_is_reported` in `crates/vibe-assets/tests/screen_reflections.rs`; `req_asset_018_a_model_goes_through_the_form_unchanged` and `req_rnd_175_a_pack_of_the_form_before_the_choice_is_refused` in `crates/vibe-assets/src/model/tests.rs` |
| 6 | `req_rnd_175_the_choice_is_kept_in_text_and_in_bytes` in `crates/vibe-scene/tests/encoding.rs` |
| 7 | `req_rnd_175_no_ray_is_searched_for_a_material_that_is_left_out` |
| 8 | `req_rnd_175_a_narrow_strip_beside_what_is_left_out_keeps_its_reflection` |

## Notes

**How the search knows it.** The picture of normals in the G-buffer holds the normal of the shape as two half floats from -1 to 1. Of a surface that is left out the first of them is kept further from 0 than 1. It is multiplied by a power of two, which moves the exponent of a half float and takes no digit from it; the numbers too small for that have a range of their own. So the G-buffer grows by nothing, and the lighting has the same normal as without the mark. An earlier form added 3 to the number and lost its small steps: on a floor with a bank of 1 degree the highlight of the sun on a coat was off by 22 steps of 255. The search and the pass that puts the reflections into the picture both ask the mark itself, not a roughness. At the highest level nothing is marked.

**One ray for four pixels.** At the low and at the medium level a ray stands for a block of four pixels, and one of them sends it. Where that one is left out, the first of the others that has a reflection sends it. The search writes down which pixel it was, beside the place that the ray hit.

**What a surface loses.** A ray also finds what stands over a surface and hides the sky from it, and it brings the light of what is lit beside it. A surface that is left out has only the sky and the probes. On smooth rock in the shade beside a sunlit road, a flat ledge at the foot of the wall then shone like open sky, and the wall lost some of its warm tone. So the choice is for surfaces on which that is not seen; a flat, smooth surface close under another is not one of them.

**Still open in issue #1461:** pixels whose reflection has all but faded still cost a full search.
