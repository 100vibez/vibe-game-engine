# REQ-RND-050: A sprite plays a list of frames of a sheet

| Field | Value |
|---|---|
| ID | REQ-RND-050 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | ADR-0014, capability "Animation of sprites"; issue #657; ADR-0044 |
| Crates | `vibe-engine`, `vibe-renderer`, `vibe-editor` |

## Requirement

An entity with the components `Sprite` and `SpriteAnimation` SHALL show the frames of a list of a sheet one after another, each for its time, once or again and again.

## Rationale

A figure that walks, a coin that turns and a fire are lists of small pictures. Without this, every game writes the same system, and makes the same mistakes: a list that gets slower when the display does, an end that is missed when a frame takes long, and a rectangle that is written in every frame.

## Acceptance criteria

1. From the frame after the one in which the sheet becomes loaded, the sprite shows the picture of the sheet and the rectangle of the frame, each frame for its time. The other fields of the `Sprite` stay as the game set them. Before that, the sprite stays as it is.
2. A frame of the app that is longer than a frame of the list goes over as many frames and repetitions as its time has. What is left of the time counts: after many thousand frames of the app, the list is where its time says.
3. A list that plays once stays at its last frame. `SpriteAnimationEnded` with the entity and the name of the list is sent once for each time that it plays, also when one frame of the app goes over the whole list. A list that repeats, and one that is changed before its end, send none.
4. The speed is a factor. A speed that is 0, below 0 or not finite, and a pause, keep the frame that is shown. A list can be started again, and one that plays already goes on when it is asked for again.
5. Another list or another sheet that a system of the phase `Update` chooses is seen in the same frame of the app, if the sheet is loaded, from its first frame with its whole time. The asset handles of the sprite are those of what it shows then.
6. A `Sprite` is written only when the picture or the rectangle is another one, and `SpriteAnimation` is never marked as changed by the engine.
7. A scene file can have the component under the name `SpriteAnimation`, with defaults for the fields that are left out. The place in the list is not part of its data. The editor can add the component and shows its fields.
8. In a scene that is drawn without being played, as in the editor, the sprite shows the first frame of its list, and nothing plays.

## Verification

Tests are in `crates/vibe-engine/tests/sprite_animation.rs` if no other file is named, with an app without a window whose frames are as long as the test says.

| Criterion | Test |
|---|---|
| 1 | `req_rnd_050_a_sprite_shows_the_frames_of_its_list_at_their_times`, `req_rnd_050_a_frame_has_its_own_time_or_a_rectangle_with_a_name`, `req_rnd_050_the_part_of_a_sprite_that_plays_is_that_of_its_frame`, `req_rnd_050_a_sprite_without_something_to_play_stays_as_it_is` |
| 2 | `req_rnd_050_a_long_frame_goes_over_frames_and_repetitions`, `req_rnd_050_the_time_does_not_drift` |
| 3 | `req_rnd_050_a_list_that_plays_once_stays_at_its_end_and_says_so_once`, `req_rnd_050_a_list_that_repeats_or_is_changed_before_its_end_says_nothing` |
| 4 | `req_rnd_050_speed_and_pause`, `req_rnd_050_play_goes_on_and_restart_starts_again` |
| 5 | `req_rnd_050_a_list_that_a_system_chooses_is_seen_in_the_same_frame`, `req_rnd_050_a_sheet_that_is_loaded_takes_the_place_of_another_in_the_same_frame`, and `req_core_011_no_two_systems_of_the_engine_change_the_same_data_with_no_order` in `frame.rs` |
| 6 | `req_rnd_050_only_a_sprite_that_shows_another_part_is_written` |
| 7 | `req_rnd_050_a_scene_file_gives_back_what_a_sprite_plays`, `req_rnd_050_the_editor_offers_the_sheets_of_the_project` and `req_rnd_050_where_a_list_is_does_not_get_into_the_data_of_the_component` in `sheet_assets.rs`, and `req_editor_067_every_added_component_is_read_by_a_game` in the editor |
| 8 | `req_rnd_050_a_scene_that_is_not_played_shows_the_first_frame` in `render_features/sprites/sheet.rs` |

## Notes

The time for 10,000 sprites that play is measured by `time_of_ten_thousand_playing_sprites`. It sets no limit.
