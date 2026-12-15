# REQ-ASSET-028: A file of tiles holds a layer of a tile map, and is loaded, waited for and packed with its sheet

| Field | Value |
|---|---|
| ID | REQ-ASSET-028 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | ADR-0014, capabilities "Tile maps" and "Assets", decision 5; issue #630; ADR-0081 |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

A text file that a person or a script writes SHALL hold the tiles of one layer of a map, row by row, and SHALL be loaded, waited for and packed together with the sheet and the picture that the layer names, as REQ-ASSET-003 to REQ-ASSET-013 state for every asset.

## Rationale

A map of 200 × 200 tiles as one entity for each tile makes a scene file of 40,000 entities ([ADR-0011](../../decisions/ADR-0011-scenes-and-worlds.md) measured 848 MB and 4.2 s for a million). A file of its own keeps the scene small, can be changed without the editor, and shows a change of one tile as a change of one line.

## Acceptance criteria

1. The file (`.vtiles`) has one field, `tiles`: one line for each row, from the top, and one word for each tile, separated by spaces. A word is the number of a cell of the sheet, or `.` for no tile, and may end with the letters `x` (mirrored left to right), `y` (mirrored top to bottom) and `r` (a quarter turn to the left). Empty lines and spaces at the ends of lines do not count.
2. A file that is wrong is refused with the line of the file and what is wrong: a row with another number of tiles than the first, a word that is no tile, a letter that is not `x`, `y` or `r` or that is there twice, a number that is too large, a field that the file does not have, and a file without tiles. The tiles fail once and are not read again.
3. An entity with a `TileLayer` waits until its tiles, its sheet and the picture of the sheet are loaded, and is marked as failed when one of them failed.
4. The build step finds the tiles and the sheet that a scene names and the picture of the sheet, with the entity that names them, and a game that is given the pack draws from it.
5. The component is in the component registry: a scene file gives it back as it was written, and the editor offers files of tiles and sheets for its fields and can add it to an entity. What the game changed at run time is not in the data of the component.

## Verification

Tests of the file are in `crates/vibe-assets/src/tile_grid/tests.rs`. Tests of the asset are in `crates/vibe-engine/tests/tile_assets.rs`, with an app without a window and files in memory behind a reader that a test can make wait.

| Criterion | Test |
|---|---|
| 1 | `req_asset_028_rows_are_lines_and_tiles_are_numbers_with_letters`, `req_asset_028_spaces_and_empty_lines_do_not_count` |
| 2 | `req_asset_028_what_is_wrong_is_said_with_its_line`, `req_asset_028_the_lines_count_from_the_quotes_in_a_file_with_line_breaks_of_two_bytes`, `req_asset_028_tiles_that_are_wrong_fail_once_with_the_line` |
| 3 | `req_asset_028_an_entity_waits_for_the_tiles_the_sheet_and_its_picture`, `req_asset_028_tiles_that_are_wrong_fail_once_with_the_line` |
| 4 | `req_asset_028_the_tiles_the_sheet_and_its_picture_go_into_the_pack_of_a_scene` |
| 5 | `req_asset_028_a_scene_file_gives_back_the_layer_and_the_editor_offers_its_files`, `req_rnd_065_what_the_game_sets_is_not_in_the_data_of_the_component` (`crates/vibe-engine/src/tile_layer/tests.rs`), `req_editor_067_every_added_component_is_read_by_a_game` (`crates/vibe-editor/tests/inspector_components.rs`) |

## Notes

Maps of other tools are not read (ADR-0081, "Maps of other tools"). The build step does not compare the cells of a map with its sheet: the renderer leaves out a cell that the sheet does not have (REQ-RND-065).
