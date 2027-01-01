# REQ-RND-152: A material can have a clear coat

| Field | Value |
|---|---|
| ID | REQ-RND-152 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1515, found with the first car whose paint names a clear coat |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-assets`, `vibe-editor` |

## Requirement

A material SHALL be able to have a clear coat: a clear layer over its surface with an amount and a roughness of its own, which reflects the lights and the surroundings without a colour, and takes from the surface under it the light that it reflects. A model file SHALL give its materials the coat of `KHR_materials_clearcoat`. How much of the coat is drawn SHALL be one choice of the frame.

## Rationale

The paint of a car is a rough metallic colour under a smooth clear layer. The engine had one highlight for each material: a roughness between the two gives a car of plastic or of satin metal, and neither has the sharp sun on a wide glow that one sees on every car. The reader of glTF named the extension among what it left out.

## Acceptance criteria

1. A material and a model file name the amount of the coat and its roughness, each from 0 to 1. A value outside is held at the end of the range. A file without the extension, or that names no amount, has no coat. A file may require the extension. A broken reference to a picture names none. The build of a pack names what it leaves out of a coat: a normal map of the coat, and pictures that are not one for the amount and the roughness.
2. The picture of a coat in a file multiplies the amount (red) and the roughness (green), both linear, and leaves the occlusion of the material as it is. It lies on the mesh where the file puts it (REQ-ASSET-044), in the same way as the occlusion map if there is one. The amount and the roughness must name one picture that lies in one way. If it lies otherwise than the occlusion map it is not applied, and the reader says so in the log. A model whose occlusion picture cannot be read is drawn with the picture of its coat.
3. A plate of a coloured metal of roughness 0.5 with a full coat of roughness 0.05, under the sun or a lamp, shows two highlights. The light that the coat adds has the same red, green and blue, and added up over the highlight it is within 3 % of the formulas of ADR-0223. 30 cm beside its middle, seen from 3 m, it is below 1 % of its peak, where the highlight of the metal is still above half of its own. This holds in deferred and in forward lighting.
4. A strong normal map on the plate changes the light of the metal by more than 20 % on average, and the added-up highlight of the coat by less than 2 %.
5. Under an even sky of 1, no pixel of a white coated ball, of metal or not, is brighter than 1.01, and its middle is above 0.95. A black surface under a full smooth coat, seen from the front, shows 4 % of the sky.
6. With reflections on the screen, a rough floor under a smooth coat mirrors a glowing block that the floor alone does not show. Where they serve a polished surface under its coat instead, a metal or not, it mirrors the block less brightly by what the coat reflects, within 4 % of the light, seen at 75 and at 82 degrees from its normal.
7. The choice has three forms: all of the coat; at the lowest level the sun's highlight, the sky and the reflection probes, without lamps and without reflections on the screen; and none.
8. A coat of 0 changes no bit of a picture, whatever its roughness, and every picture of a scene that has had no coat is the same as before. A coated object leaves the light of a surface beside it as it is. When a coat comes to an object and goes again, a polished metal beside it and the object itself have the light of before within 1 %, with reflections on the screen. With forward lighting the part of the surroundings that a surface reflects is then kept in steps of 1/255, so for a dark metal, which reflects little, it may change by one such step.
9. The time of a full coat on every pixel at 1920 × 1080 is measured at each level. All of the coat takes at most 0.5 ms more under the sun alone, on the Apple M5.
10. Coated spheres are compared with the path tracer: a white metal under a full coat gives back the light of an even sky within 1 %, and the mean light of coated metal spheres in the sun is as near to the path tracer as that of the same metal without a coat, within 3 %.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_152_*` in `crates/vibe-assets/src/gltf_loader/clear_coat.rs` and `crates/vibe-renderer/src/pbr/coat.rs` |
| 2 | `req_rnd_152_the_coat_of_a_file_is_drawn_with_its_picture`, `req_rnd_152_the_picture_of_a_coat_is_read_where_the_file_puts_it` and `req_rnd_152_a_coat_does_not_wait_for_a_lost_occlusion` in `crates/vibe-engine/tests/render_features/clear_coat/files.rs`; `req_rnd_152_*` in `crates/vibe-engine/src/render/textures/coat.rs`; `req_rnd_152_the_picture_of_a_coat_has_its_place_on_the_mesh` in `clear_coat.rs` and `req_rnd_152_the_picture_of_a_coat_lies_as_the_occlusion_does` in `tests/placement.rs`, both of the glTF reader. The line in the log was checked by inspection |
| 3 | `req_rnd_152_a_coat_adds_a_narrow_highlight_without_a_colour` in `clear_coat/highlight.rs` |
| 4 | `req_rnd_152_a_normal_map_does_not_reach_the_coat` in the same file |
| 5 | `req_rnd_152_a_coat_takes_from_the_surface_what_it_reflects` and `req_rnd_152_the_coat_mirrors_the_sky` in `clear_coat/surroundings.rs` |
| 6 | `req_rnd_152_reflections_on_the_screen_serve_the_coat` and `req_rnd_152_reflections_on_the_screen_pass_through_the_coat` in the same file |
| 7 | `req_rnd_152_the_lowest_level_has_the_highlight_of_the_sun_alone` in `clear_coat/levels.rs`; `req_rnd_152_the_clear_coat_is_a_choice_with_two_forms` in `crates/vibe-renderer/src/render_choices/tests.rs` |
| 8 | `req_rnd_152_a_coat_of_zero_changes_nothing`, `req_rnd_152_a_coat_comes_and_goes` and `req_rnd_152_a_surface_beside_a_coated_one_keeps_its_light` in `clear_coat/levels.rs`; `scripts/same_pictures.sh` against `develop`, reported in the pull request |
| 9 | `time_of_a_clear_coat_on_every_pixel` in `clear_coat/cost.rs`, run by hand |
| 10 | `cargo run --release -p vibe-reference -- furnace-coat sun-coat sun-metal`, reported in the pull request |

## Notes

Not covered: a coat with a colour, a thickness or another refractive index, a normal map of the coat, the darkening of the surface by light that is caught under the coat, and drops of water.

With forward lighting the reflections on the screen serve the surface under the coat, because the G-buffer of that way to light has no room for the coat. The coat mirrors the sky and the reflection probes there.

How open the sky is to the coat follows the light probes in the direction in which the surface under it mirrors, so a strong normal map can change the brightness of the sky in the coat near an opening of a dark room.
