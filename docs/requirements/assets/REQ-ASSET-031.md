# REQ-ASSET-031: A normal map keeps the 16 bits of its file

| Field | Value |
|---|---|
| ID | REQ-ASSET-031 |
| Area | Assets |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #1308; ADR-0008, amendment of 2026-12-26 |
| Crates | `vibe-assets`, `vibe-engine`, `vibe-renderer` |

## Requirement

A normal map from a picture file with 16 bits for each channel SHALL reach the surface with the 16 bits of the file on a device that has a texture format for them, and with at least 11 bits on every other device, a browser included; the settings of the picture SHALL be able to say that the map gets 8 bits and is compressed like every other one.

## Rationale

Every picture was cut to 8 bits for each channel when it was loaded, without a word. With 8 bits a direction has steps of 1/127.5. A nearly flat surface, such as water with a slope of 0.0128, then has two or three directions in all, and a highlight on it shows them as hard lines, like the height lines of a map (issue #1308). A file with 16 bits changed nothing, so an artist who did the right thing got the same picture.

The 16 bits cost memory: such a map is not compressed and needs four bytes for each pixel where a compressed map needs one. So the file decides, and the picture's settings can take the decision back.

## Acceptance criteria

The steps are given in parts of a direction, whose X and Y go from -1 to 1.

1. A normal map from a file with 16 bits for each channel is a texture with 16 bits for X and for Y. Each stored direction is at most half a step of 16 bits (1/65,535) from the direction in the file. On a ramp of 256 pixels whose slope goes evenly from -0.0128 to 0.0128, every pixel has a direction of its own; from a file with 8 bits the same ramp has at most five. A file with 16 bits in which every value is one of 8 bits (a multiple of 257, as some programs write a picture of 8 bits) is taken as a file with 8 bits, and the log says so.
2. The smaller sizes of the map are made from the exact directions of the size above, not from its rounded pixels, and are at most one step of 16 bits (1/32,767.5) from the mean of the four pixels above. A map whose green points down (REQ-RND-038) is turned with all its bits. A direction that the file stores with another length than 1 is brought to length 1, as with 8 bits.
3. Only the directions of a surface keep 16 bits. The colour, the roughness and metalness, and the occlusion of the same file have 8 bits as before.
4. The setting `normal_bits` of a picture, beside the settings of REQ-RND-041, has two values: `"file"`, which is also the meaning of no setting, and `"eight"`. With `"eight"` the map has 8 bits and is compressed like every other normal map, also from a file with 16 bits. Another value is an error that names the file. A file with 8 bits gives the same texture with both values.
5. A map with 16 bits is not given to an encoder. It is kept in the folder of the made textures, once, and is read back from there with its 16 bits. One line of the log, written when the map is made and not when it is read back, names the map, says how much memory it needs and how much it would need with `"normal_bits": "eight"`, and names that setting.
6. A device that has the texture format of whole numbers with 16 bits keeps the map in it. The format is asked for only of a device that has it. On a shiny surface with the ramp of criterion 1 across it, the largest step of the highlight from one column of the picture to the next is at most 8 % of the range of the highlight. With 8 bits it is more than 50 % of a range that is less than 60 % of the first.
7. Every other device, a browser included, keeps the map as floats of 16 bits. X and Y of a stored direction are then at most 1/2,048 from those with 16 bits, which is half a step of 11 bits, and at most 1/4,096 where they are below zero. On the surface of criterion 6 the largest step of the highlight is at most 22 % of its range. A game can ask for the floats on every device (`TextureSettings::fine_normals`), so that a desktop shows what a browser shows; the picture of this criterion is made so.

## Verification

| Criterion | Verification |
|---|---|
| 1, 4 | `req_asset_031_a_gentle_slope_keeps_its_steps_from_a_file_with_16_bits` and `req_asset_031_a_file_of_16_bits_with_values_of_8_bits_is_a_map_of_8_bits` in `crates/vibe-assets/src/gpu_texture/importer/tests/sixteen_bits.rs`; for the setting in a `.vmeta` file, `req_asset_031_the_bits_of_a_normal_map_are_a_setting_of_its_picture` in `crates/vibe-assets/tests/import_settings.rs` |
| 2 | `req_asset_031_the_smaller_sizes_and_a_turned_green_keep_the_bits` and `req_asset_031_a_direction_of_another_length_is_made_one` in `sixteen_bits.rs` |
| 3 | `req_asset_031_the_other_textures_of_a_picture_have_8_bits` in `sixteen_bits.rs` |
| 5 | `req_asset_031_a_map_with_16_bits_is_not_compressed_and_is_kept_once` in `sixteen_bits.rs`, which also puts another map under the name of the kept file and gets that one; `req_asset_031_a_normal_map_with_16_bits_is_read_back_with_them` in `crates/vibe-assets/src/gpu_texture/ktx2_file.rs`. The lines of the log by inspection of `make` and `report_bits` in `crates/vibe-assets/src/gpu_texture/importer.rs` |
| 6, 7 | `req_asset_031_a_highlight_on_a_gentle_surface_has_no_steps` in `crates/vibe-engine/tests/render_features/normal_bits.rs` (three pictures: the best form of the device, floats, 8 bits); `req_asset_031_the_device_decides_the_form_and_a_game_can_ask_for_floats`, `req_asset_031_a_texture_is_given_the_form_of_the_device` and `req_asset_031_floats_of_16_bits_keep_at_least_11_bits_of_a_direction` in `crates/vibe-engine/src/render/textures/fine.rs` |

## Notes

- **What was measured.** On an RTX 2080 SUPER, with the ramp across 116 columns of the picture, a roughness of 0.07 and a range of the highlight of about 54 of 255 levels: the largest step was 3.7 % of the range with whole numbers of 16 bits, 16.3 % with floats, and 83 % with 8 bits, of a range of only 20 levels: two flat bands, and the top of the highlight is missing, because no pixel has the direction that mirrors the light into the lens. The 3.7 % is the steepest part of the smooth highlight itself.
- **The floats are not as smooth as the numbers.** A float of 16 bits has 11 bits between a half and one, which is where X and Y above zero are stored. On the ramp that is a step every five columns, of 3 to 8 levels of 255. The largest step is about a fifth of that with 8 bits, and can still be seen on a mirror-like surface. Issue #1437 is the work that removes them: floats that hold the direction with its sign, which are finest around zero. No browser was used for the measurement: the picture was made on the desktop with the floats that a browser gets.
- **The format is asked for only where it can be used.** A device gets it when its adapter has the feature and can mix the pixels of such a texture. A driver may offer the formats without mixing; no such desktop driver is known, and a device of that kind keeps the map as floats.
- **The floats are made by the thread that makes the texture**, so the thread that draws only sends bytes to the GPU.
- **The megabytes of the log** are millions of bytes, as in the message for a texture that does not fit into the memory of the GPU. With `"normal_bits": "eight"` the line gives a quarter of the memory where the map would be compressed, and a half where it would not: without an encoder, or with a side that is no multiple of 4.
- **The editor** has no place for the import settings of a picture. The setting is written into the `.vmeta` file by hand, like the others ([Materials](../../rendering/materials.md)).
- **Pictures inside a model** follow the setting in the file beside the model, as the other settings do.
- A map with 16 bits is never compressed, so the limit of 2.5° of ADR-0008 does not apply to it.
