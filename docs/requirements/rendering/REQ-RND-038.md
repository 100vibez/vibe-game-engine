# REQ-RND-038: A setting says that green points down in a normal map

| Field | Value |
|---|---|
| ID | REQ-RND-038 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | REQ-RND-016, criterion 5; issue #557; ADR-0023 |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

The import settings beside a picture or a model SHALL be able to say that green points down in its normal maps, and the engine SHALL then show their relief the right way around.

## Rationale

glTF says that green points to the top of the picture (REQ-RND-004). Some tools write it the other way, and the file does not say so. Pits then look like bumps. Without a setting, the only way out is to change the pictures. All 23 normal maps of Intel Sponza are made this way.

## Acceptance criteria

1. The setting of a model is for the normal maps inside its file.
2. The setting of a picture is for that picture, also when a model names it as a file of its own. The result is the same as with a picture whose green is turned around.
3. Without the setting, green points up, as before.
4. Settings that cannot be read, or with another value, are an error in the log that names the file. The asset is loaded and drawn as if it had no settings.
5. Only normal maps are changed. A picture that is also used for colours keeps them. A texture that was compressed and kept for one value of the setting is not used for the other.
6. A pack has the settings of its assets that the engine reads, and a game draws from the pack what it draws from the files. Settings that are not valid stop the build of the pack, with the name of the file.
7. Intel Sponza has the setting for its 23 normal maps when the script of the repository fetches it.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_038_the_setting_of_a_model_is_for_the_maps_inside_it` and `req_rnd_038_a_map_next_to_a_model_has_its_own_setting` in `crates/vibe-engine/tests/render_features/normal_green.rs` |
| 2 | `req_rnd_038_the_setting_of_a_picture_turns_its_relief_around` there, with and without the effects that read the directions of the surfaces, and `req_rnd_038_a_map_next_to_a_model_has_its_own_setting` |
| 3 | The same tests, and `req_rnd_038_the_way_green_points_is_read` in `crates/vibe-assets/tests/import_settings.rs` |
| 4 | `req_rnd_038_settings_that_are_not_valid_are_an_error_with_the_file` there, and `req_rnd_038_a_picture_with_settings_that_are_not_valid_is_drawn` in `normal_green.rs`. The line in the log is read in the code |
| 5 | `green_that_points_down_is_turned_around_in_normal_maps_only` and `a_normal_map_is_kept_once_for_each_way_that_green_points` in `crates/vibe-assets/src/gpu_texture/importer/tests.rs` |
| 6 | `req_rnd_038_a_pack_has_the_settings_that_the_engine_reads` and `req_rnd_038_settings_that_are_not_valid_stop_the_build_of_a_pack` in `import_settings.rs`, `req_rnd_038_a_pack_gives_the_same_picture` in `normal_green.rs`, and `req_rnd_038_the_settings_of_a_picture_come_into_the_pack_of_its_scene` in `crates/vibe-engine/tests/scene_assets.rs` |
| 7 | By running `scripts/fetch_sponza.py` on a copy of the scene without the settings, and then with `--check` |

## Notes

How to write the setting is in [Materials](../../rendering/materials.md#normal-maps-with-green-pointing-down).

A model whose pictures are files next to it needs one settings file for each normal map. The setting of the model does not count for them, because a second model can show the same picture (ADR-0023).
