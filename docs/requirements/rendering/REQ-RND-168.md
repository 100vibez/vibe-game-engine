# REQ-RND-168: A scene can state the colour of its ground for the light of the sky

| Field | Value |
|---|---|
| ID | REQ-RND-168 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1731, from the undersides of rocks, ledges and leaves on the second route of the drive (#1589), which were near black beside ground in full light |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-scene` |

## Requirement

A scene SHALL be able to state the colour of its ground. Where the sky lights the surroundings, a matt face SHALL then receive, in the place of the lower half of the picture of the sky, that colour times the light that falls on level ground in the open. A scene that states no colour SHALL be lit as before.

## Rationale

Where only the sky lights the surroundings, a matt face that looks down receives the lower half of the picture of the sky and nothing else. That picture has no ground of the scene. The sky that was measured on the drive holds one flat dark colour below its horizon, about a tenth of the sky above it. So the undersides of rocks, ledges and leaves are near black beside ground that lies in full light, and a wall gets half of that dark. Real ground sends back a share of the light that falls on it, in its own colour.

Light that bounces between surfaces is measured by probes, which is the larger step for an outdoor scene and stays where the plan has it. One colour for the whole ground costs one number, and a few additions in a pixel.

## Acceptance criteria

1. The scene setting `AmbientGround` has a `color`, the share of the light that the ground sends back, in linear RGB. A scene file names it as `"AmbientGround": { "color": [r, g, b] }` on an entity, and it is read and kept as the other settings of a scene are (REQ-RND-032); of several, the first counts. A scene has none unless it states one, and then no picture and no count of the engine changes.
2. With the setting, the light of the sky on a matt face with the normal `N` is `sky(N) + below × (colour × level - sky(down))`, and not less than 0. `sky` is the light of the sky on a face that looks that way, `below` is `0.5 - 0.5 × N.y`, the part of the lower half that the face sees, and `level` is the light on level ground (criterion 4). A face that looks straight down therefore shows its own colour times the colour of the ground times the light on level ground, within 2 %. A face that looks straight up keeps its light to the last bit, and so does level water without ripples. A face within about a tenth of a degree of straight up counts as one that looks straight up: where all pixels are lit at once, the normal of a pixel is kept in 16-bit floats and can come back one or two steps of a float below straight up. All of this holds in both ways to light surfaces.
3. A vertical wall gains half of what a face that looks straight down gains, within 2 %.
4. The light on level ground is that of the frame: the light of the sky on a face that looks straight up, the ambient light, and for each directional light its colour times the sine of its height over π, without a shadow. A higher sun gives more. Without a sun it is the share of the sky and of the ambient light alone.
5. The far side of a thin surface (REQ-RND-154) that looks down receives the ground as a face that looks down does, where the light of the surroundings passes through thin surfaces.
6. The colour is carried in the uniform of the lights of the scene, in a number that was not used. The uniform keeps its size and the places of its other numbers.
7. Every form of the shader of surfaces is valid with it.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_168_a_scene_file_names_the_colour_of_its_ground` in `crates/vibe-renderer/src/ambient_ground.rs`, `req_rnd_168_a_scene_states_the_colour_of_its_ground_and_the_first_counts` in `crates/vibe-engine/src/scene_settings/tests.rs`, `req_rnd_168_the_lights_carry_the_ground_only_of_a_world_that_states_it` in `crates/vibe-engine/src/render/extraction/light_direction_tests.rs`; the same pictures and the same counts as `develop` (`vibe-benchmark same` and `counts --check`), reported in the pull request |
| 2 | In `crates/vibe-engine/tests/render_features/ground_colour.rs`: `req_rnd_168_a_face_that_looks_down_shows_the_ground_under_the_light_of_the_day`, which takes the light on level ground from a face that looks up in the same light, `req_rnd_168_a_face_that_looks_up_keeps_its_light_to_the_last_bit`, which also takes a level floor from a camera for which the deferred way returns the normal below straight up, and `req_rnd_168_the_ground_counts_where_the_open_part_of_the_sky_is_found` for the cells of REQ-RND-156; `req_rnd_168_level_water_without_ripples_keeps_its_picture_to_the_last_bit` in `crates/vibe-engine/tests/render_features/ground_colour/water.rs` |
| 3 | `req_rnd_168_a_wall_gets_half_of_what_a_face_that_looks_down_gets` in `ground_colour.rs`, under a sky that is brighter above than below |
| 4 | `req_rnd_168_the_light_on_level_ground_follows_the_sun_and_the_sky` in `ground_colour.rs`: no sun, a sun at 30 degrees and one at 60 |
| 5 | `req_rnd_168_the_far_side_of_a_thin_surface_that_looks_down_receives_the_ground` in `crates/vibe-engine/tests/render_features/ground_colour/thin.rs` |
| 6 | `req_rnd_168_the_colour_of_the_ground_is_one_number_of_the_uniform` and `req_rnd_168_the_uniform_keeps_its_size_and_both_shaders_read_the_ground_where_it_is` in `crates/vibe-renderer/src/light_uniform.rs` |
| 7 | The tests that validate every form of the shader of surfaces, in `crates/vibe-renderer/src/pbr/surface_shader.rs` and beside the passes |

## Notes

**Out of scope.** Light that bounces between surfaces, and the colours that a terrain itself has: the ground has one colour everywhere. The mode in which probes measure the light (`IndirectLight::Probes`) keeps its own way and does not read the setting. No shadow falls on the ground: it is lit as level ground in the open, also under a roof and in a gorge.

**What reads it.** The light of the sky on matt surfaces, and on the far side of thin surfaces. Reflections, the fog, the lit air, sprites and the picture of the sky itself do not.

**Level water.** Water without ripples looks straight up. Ripples of strength 1 are at most 0.014 steep, so the water then sees at most 0.00005 of the lower half, in its own colour and not in its mirror (from the slopes in the shader, not measured).

**Levels of hardware (#1585).** The same at every level: one number of the uniform, and in a pixel of a scene that states a colour two more reads of the small map of the light of the sky. A scene without the setting reads nothing more.

**The colour.** Each part counts from 0 to 1 and is carried in 10 bits. The exposure of the camera does not change it. The Environment pane of the editor has no section for the setting yet; the editor keeps a value that a scene file has and shows it on its entity.
