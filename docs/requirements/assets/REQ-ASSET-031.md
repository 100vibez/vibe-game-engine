# REQ-ASSET-031: A normal map keeps the 16 bits of its file

| Field | Value |
|---|---|
| ID | REQ-ASSET-031 |
| Area | Assets |
| Priority | Medium |
| Status | Implemented |
| Source | Issues #1308 and #1437; ADR-0008, amendments of 2026-12-26 |
| Crates | `vibe-assets`, `vibe-engine`, `vibe-renderer` |

## Requirement

A normal map from a picture file with 16 bits for each channel SHALL reach the surface with the 16 bits of the file on a device that has a texture format for them, and on every other device, a browser included, with at least 12 bits everywhere and finer steps than those of 16 bits where the surface is nearly level; the settings of the picture SHALL be able to say that the map gets 8 bits and is compressed like every other one.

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
7. Every other device, a browser included, keeps the map as floats of 16 bits. The floats hold X and Y of the direction themselves, from -1 to 1, so that their finest steps are around a level surface. A stored X or Y is at most half a step of a float from that with 16 bits: at most 1/4,096 anywhere, and where X or Y is within 0.03 of zero the step of the floats is finer than that of the whole numbers of 16 bits. On the surface of criterion 6 the largest step of the highlight is at most 8 % of its range, as with the whole numbers. A game can ask for the floats on every device (`TextureSettings::fine_normals`), so that a desktop shows what a browser shows; the picture of this criterion is made so.
8. The shader reads a normal map as the texture that is bound holds it: directions with a sign from the floats, numbers from 0 to 1 from every other form. A map whose file is replaced under the same handle by a file of another form is read in its new form as soon as the new texture is bound, and in its first form again when the first file comes back. On a surface near a mirror, with a roughness of 0.03 and the ramp of criterion 1 across it, the largest step of the highlight is at most 10 % of its range, with the floats and with the best form of the device.

## Verification

| Criterion | Verification |
|---|---|
| 1, 4 | `req_asset_031_a_gentle_slope_keeps_its_steps_from_a_file_with_16_bits` and `req_asset_031_a_file_of_16_bits_with_values_of_8_bits_is_a_map_of_8_bits` in `crates/vibe-assets/src/gpu_texture/importer/tests/sixteen_bits.rs`; for the setting in a `.vmeta` file, `req_asset_031_the_bits_of_a_normal_map_are_a_setting_of_its_picture` in `crates/vibe-assets/tests/import_settings.rs` |
| 2 | `req_asset_031_the_smaller_sizes_and_a_turned_green_keep_the_bits` and `req_asset_031_a_direction_of_another_length_is_made_one` in `sixteen_bits.rs` |
| 3 | `req_asset_031_the_other_textures_of_a_picture_have_8_bits` in `sixteen_bits.rs` |
| 5 | `req_asset_031_a_map_with_16_bits_is_not_compressed_and_is_kept_once` in `sixteen_bits.rs`, which also puts another map under the name of the kept file and gets that one; `req_asset_031_a_normal_map_with_16_bits_is_read_back_with_them` in `crates/vibe-assets/src/gpu_texture/ktx2_file.rs`. The lines of the log by inspection of `make` and `report_bits` in `crates/vibe-assets/src/gpu_texture/importer.rs` |
| 6, 7 | `req_asset_031_a_highlight_on_a_gentle_surface_has_no_steps` in `crates/vibe-engine/tests/render_features/normal_bits.rs` (three pictures: the best form of the device, floats, 8 bits); `req_asset_031_the_device_decides_the_form_and_a_game_can_ask_for_floats`, `req_asset_031_a_texture_is_given_the_form_of_the_device` and `req_asset_031_floats_of_16_bits_hold_the_direction_with_a_sign` in `crates/vibe-engine/src/render/textures/fine.rs` |
| 8 | `req_asset_031_floats_show_no_bands_on_a_mirror` and `req_asset_031_a_map_that_changes_its_form_is_read_in_its_new_form` in `normal_bits.rs`; that only the format of the floats holds a sign, in `req_asset_031_a_texture_is_given_the_form_of_the_device` |

## Notes

- **What was measured.** On an RTX 2080 SUPER, with the ramp across 116 columns of the picture, a roughness of 0.07 and a range of the highlight of about 54 of 255 levels: the largest step was 3.7 % of the range with whole numbers of 16 bits, 3.8 % with the floats, and 83 % with 8 bits, of a range of only 20 levels: two flat bands, and the top of the highlight is missing, because no pixel has the direction that mirrors the light into the lens. The 3.7 % is the steepest part of the smooth highlight itself. With a roughness of 0.03 the range is about 100 levels and the largest step 6.8 % with the whole numbers and 7.3 % with the floats. The software driver gives 3.6 % and 3.6 %, and 6.9 % and 6.9 %. An Apple M5 gives 3.8 % and 3.9 %, and 6.3 % and 7.0 %, and 83 % with 8 bits.
- **The floats first held numbers from 0 to 1** (issue #1437). A float of 16 bits has 11 bits between a half and one, which is where X and Y above zero were then stored: on the ramp a step every five columns, of 3 to 8 levels of 255. The largest step of the highlight was 13.9 % of its range on the software driver and 16.6 % on the RTX 2080 SUPER, and near a mirror 26.1 % and 30.8 %. The floats that hold the direction with its sign are as smooth as the whole numbers on both. No browser was used for the measurement: the picture was made on the desktop with the floats that a browser gets.
- **Who tells the shader.** Whether a map holds a sign is a property of the texture, not of the material, and is known only when the map arrives. It is one bit of the texture flags in the row of the object (`TextureFlags::NORMAL_HAS_SIGN`), set by the code that binds the texture and kept with the bound textures, so that a row cannot say one form while the other is bound.
- **The format is asked for only where it can be used.** A device gets it when its adapter has the feature and can mix the pixels of such a texture. A driver may offer the formats without mixing; no such desktop driver is known, and a device of that kind keeps the map as floats.
- **The floats are made by the thread that makes the texture**, so the thread that draws only sends bytes to the GPU.
- **The megabytes of the log** are millions of bytes, as in the message for a texture that does not fit into the memory of the GPU. With `"normal_bits": "eight"` the line gives a quarter of the memory where the map would be compressed, and a half where it would not: without an encoder, or with a side that is no multiple of 4.
- **The editor** has no place for the import settings of a picture. The setting is written into the `.vmeta` file by hand, like the others ([Materials](../../rendering/materials.md)).
- **Pictures inside a model** follow the setting in the file beside the model, as the other settings do.
- A map with 16 bits is never compressed, so the limit of 2.5° of ADR-0008 does not apply to it.
