# REQ-AUDIO-011: An `AudioSource` plays a `.vsound` file that the engine computes while it plays, a little different at each play

| Field | Value |
|---|---|
| ID | REQ-AUDIO-011 |
| Area | Audio |
| Priority | Medium |
| Status | Verified |
| Source | Issue #938, step 2 of `docs/decisions/ADR-0118-sounds-computed-from-a-description.md` (study #930) |
| Crates | `vibe-audio`, `vibe-assets`, `vibe-engine`, `vibe-editor` |

## Requirement

A file kind of its own, `.vsound` (TOML), SHALL describe one computed voice with the fields of the description of REQ-AUDIO-009. The engine SHALL load the `.vsound` file that an `AudioSource` names, told by its ending, as an asset into a store of descriptions, and the source SHALL play it through the same voice as a file, with its group, the volumes, its place in the world, `volume`, `pitch`, `looped`, play, stop, pause and resume; `streamed` SHALL be ignored for it. The samples SHALL be computed on the thread of the sound device while the sound plays, at the rate of the output. Each play SHALL get a seed drawn from a generator of the output that is seeded once, so that the same input in the same order gives the same sounds; a source SHALL be able to fix its seed.

## Rationale

ADR-0118 proposes sounds that the engine computes when they play, a little different at each play, so that a repeated act does not sound the same, written as small text files that a designer changes without a build. Step 1 (REQ-AUDIO-009) computes a voice from a description; this step lets a game play one as it plays a file, with everything that a file has. A generator seeded once keeps a run of a game repeatable, as the tests and a replay need.

## Acceptance criteria

1. A `.vsound` file is TOML whose fields all have defaults, and whole numbers are read as numbers; a file that is not TOML, names a field that a description does not have, or gives a value of the wrong kind fails with its line. The engine loads the file that an `AudioSource` names into `Assets<SoundDescription>`, with its handle in `AudioSourceAssets::description`, streamed or not: the source waits for it and plays in the frame in which it is loaded; a wrong or missing file fails once, with its line in the log, is not read again, and plays nothing.
2. A file is a `.vsound` file by its ending, in any case. A source that names one plays the samples of its description and seed at the rate of the output, unchanged, in both channels, and ends at their end.
3. Each play of a source without a seed gets a new seed from a generator of the output that is seeded once: three plays differ, and two runs of the same input give the same samples. Sounds that start in one frame draw their seeds in the order of their entities. A source with a seed plays the same at each play; a scene file gives a source its seed.
4. `volume`, the group and `AudioVolumes`, the place in the world, `pitch` (a factor on the speed: 2 plays in half the time), `looped` (each round with the next seed that the seed of the play draws), pause, resume and stop apply as to a file; `streamed` changes nothing.
5. `assets_of_scenes` finds the `.vsound` file of an `AudioSource`, it goes into the pack of a scene and a game reads it from there, and `AssetHolds` keeps one loaded without an entity.
6. `vibe-assets` gives a `.vsound` file the asset type of a sound, and the editor's Assets pane shows it as a sound.
7. A `.vsound` file that changes while the game plays in the editor is read again into the same handle.

## Verification

Unit tests in `crates/vibe-audio/src/components.rs`, `computed.rs`, `synth/tests/mod.rs`, `crates/vibe-assets/src/path.rs`, `crates/vibe-editor/src/shell/assets/tests.rs` and `crates/vibe-engine/src/asset_reload/tests.rs`, and integration tests through the offline output in `crates/vibe-audio/tests/vsound.rs` and `crates/vibe-engine/tests/vsound_assets.rs`. They run for each pull request.

| Criterion | Test |
|---|---|
| 1 | `req_audio_011_a_vsound_file_names_only_what_it_changes`, `req_audio_011_a_wrong_vsound_file_fails_with_its_line`, `req_audio_011_a_source_waits_for_its_vsound_file_and_plays_it`, `req_audio_011_a_vsound_file_that_is_wrong_fails_once_with_the_line`, `req_audio_011_a_vsound_that_is_wrong_or_missing_plays_nothing` |
| 2 | `req_audio_011_a_vsound_file_is_told_by_its_ending`, `req_audio_011_a_vsound_plays_its_description_at_the_rate_of_the_output`, `a_computed_sound_gives_the_samples_of_its_seed_once` |
| 3 | `req_audio_011_each_play_draws_a_new_seed_and_a_run_gives_the_same_sounds`, `req_audio_011_sounds_that_start_in_one_frame_draw_their_seeds_in_the_order_of_their_entities`, `req_audio_011_a_source_with_a_seed_plays_the_same_at_each_play`, `req_audio_011_a_scene_file_gives_a_source_its_seed` |
| 4 | `req_audio_011_the_volume_and_the_group_apply_as_to_a_file`, `req_audio_011_a_vsound_is_heard_from_its_place_in_the_world`, `req_audio_011_a_pitch_of_two_plays_in_half_the_time`, `req_audio_011_a_looped_vsound_plays_on_with_new_seeds`, `a_looped_computed_sound_starts_again_with_the_seeds_of_its_seed`, `req_audio_011_a_vsound_pauses_resumes_and_stops_as_a_file`, `req_audio_011_streamed_is_ignored_for_a_vsound` |
| 5 | `req_audio_011_the_vsound_file_of_a_source_goes_into_the_pack_of_a_scene`, `req_audio_011_a_game_holds_a_vsound_file_without_an_entity` |
| 6 | `req_audio_011_a_vsound_file_is_a_sound`; `req_editor_016_kinds_follow_the_extension` |
| 7 | `req_audio_011_a_vsound_file_that_changed_is_read_again` |

## Notes

The seed of the generator of the output is the same in every run; ADR-0118 asks the maintainer whether it should come from the clock instead (its question 3). The source that gives a computed voice to the mixer takes any model of a sound that makes its samples from a seed and a rate, so that the impacts of ADR-0124 (#977) play through the same path.

`assets/sounds/jump.vsound` and `pickup.vsound` are the jump and the pick-up of the study. The ignored test `the_jump_and_the_pick_up_are_written_as_wav_files_through_the_output` in `crates/vibe-audio/tests/vsound.rs` plays each three times through the offline output and writes them to `target/vsound/`.
