# REQ-RND-043: A frame without 3D objects shows colours as they are stored

| Field | Value |
|---|---|
| ID | REQ-RND-043 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #654; ADR-0014, decision 4 and rule 2; ADR-0039 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

A game SHALL be able to choose a frame without solid 3D objects, sky and light, in which a colour reaches the screen as its picture stores it.

## Rationale

A 2D game has no use for the surfaces of solid objects, for a sky or for tone mapping, and its pictures have to look as they were drawn. Every frame had a surface: `Surface` had only the versions `Deferred` and `Forward`, and their first passes also cleared the depth and the picture. The sky was prepared at the start of every game, with 90 draw calls. `Tonemapping::None` was there, but no test said what it does to a colour.

## Acceptance criteria

1. With the surface "none", the frame has no pass, texture or pipeline that belongs to solid objects or the sky. What is added later still finds the lit picture and the depth: the picture has the colour of the background, and the depth says that nothing is there.
2. The background is given as a colour of a picture file. Every value of each channel has the same bytes on the screen.
3. One ready configuration is for 2D games. In it, every pixel of a picture that is drawn pixel by pixel reaches the screen with the bytes of its file, also beside a very different pixel, and also on a display whose format does not encode colours by itself.
4. Solid objects of the scene are not drawn, and leave no trace in the picture, whatever is chosen for smoothing, exposure, bloom, tone mapping, the render size, transparent objects and the debug views of depth, of its pyramid and of overdraw.
5. Every other setting works or is refused:
   - Transparent objects and texts in the world are drawn over the background, with the shadows and the indirect light that are chosen.
   - Ambient occlusion, contact shadows and reflections are refused. The error names the setting and what to choose. While a game runs, the frame before goes on.
   - A feature of the game that needs normals is refused with the name of its pass.
6. The sky and its light are prepared only while something in the frame reads them. That includes the first frame in which something does.
7. The surface can be changed to and from "none" while the game runs. Each picture is that of a fresh start.
8. The default configuration, its pictures and the counts of its work stay as they were.

## Verification

Pictures are tested in `crates/vibe-engine/tests/render_features/without_surface.rs`, and the passes of the frame in `crates/vibe-renderer/src/pipeline_builder/background.rs`.

| Criterion | How |
|---|---|
| 1 | `req_rnd_043_a_frame_without_a_surface_has_no_pass_of_it` in `background.rs`, and `req_rnd_043_the_frame_makes_and_draws_little_and_no_sky` for textures and pipelines. The tests of criteria 2, 4 and 5 draw over the picture and the depth |
| 2 | `req_rnd_043_the_background_is_the_colour_that_was_given`, with all 256 greys and 256 colours |
| 3 | `req_rnd_043_a_picture_reaches_the_screen_with_the_bytes_of_its_file`, with every value of each channel at two sizes, and `req_rnd_043_the_bytes_are_the_same_on_a_display_without_the_curve` |
| 4 | `req_rnd_043_solid_objects_leave_no_trace_in_the_picture`, with moving objects |
| 5 | `req_rnd_043_transparent_objects_are_lit_over_the_background`, `req_rnd_043_a_text_in_the_world_is_drawn_over_the_background` and `req_rnd_043_a_refused_setting_is_named_and_changes_nothing`; `req_rnd_043_what_needs_a_surface_is_refused_by_its_name` in `pipeline_config.rs`, and `req_rnd_043_a_feature_of_the_game_is_told_that_there_are_no_normals` in `background.rs` |
| 6 | `req_rnd_043_the_light_of_the_sky_is_read_only_by_what_it_lights` in `background.rs`, `req_rnd_043_the_frame_makes_and_draws_little_and_no_sky` and `req_rnd_043_a_text_in_the_world_is_drawn_over_the_background` |
| 7 | `req_rnd_043_the_surface_can_be_changed_while_the_game_runs` |
| 8 | `scripts/same_pictures.sh`, `vibe-benchmark counts --check tools/benchmark/counts.json`, and `req_rnd_043_the_background_is_not_in_a_frame_with_a_sky` |

## Notes

Sprites are not part of this (#628). The tests draw their pictures with a feature of a game (REQ-RND-030).

The shadow maps and the probes of indirect light are made from all solid objects of the scene. With the surface "none" and shadows on, an object that is not drawn still casts its shadow on transparent ones.

The renderer still describes a default sun and ambient light for a scene without lights. It costs a few bytes in a buffer, and nothing in a 2D frame reads it.

The ready configuration for 2D games has no dithering ([REQ-RND-108](REQ-RND-108.md)): its noise moves a colour that is exactly on a step, and criterion 3 asks for the bytes of the file.
