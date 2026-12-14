# REQ-ASSET-027: A sheet names its picture, its cells, its rectangles and its lists of frames

| Field | Value |
|---|---|
| ID | REQ-ASSET-027 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | ADR-0014, capabilities "Sprites and sheets", "Animation of sprites" and "Assets"; issue #657; ADR-0044 |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

A text file that a person writes SHALL name a picture, its equal cells, its rectangles with names and its lists of frames with times, and SHALL be loaded, waited for, packed and removed together with its picture, as REQ-ASSET-003 to REQ-ASSET-013 state for every asset.

## Rationale

The figures of a 2D game are cut from sheets. Without a file for them, the rectangles and the times of every movement are numbers in the code of the game, and nobody but a programmer can change them. A number that is wrong is seen only when the wrong part is on the screen.

## Acceptance criteria

1. A sheet has a picture, a grid of equal cells, rectangles with names and lists. Each frame of a list is the number of a cell or the name of a rectangle. The list has one time for all its frames, and a frame can have its own.
2. A sheet that is wrong is refused, with the line, the entry and what is wrong, in one line of text: a field that a sheet does not have, a frame that the grid or the rectangles do not have, a list without frames, a time that is not a finite number above 0, and a cell, a grid or a rectangle without a size. The log names the file too. The sheet fails once and is not read again.
3. A grid or a rectangle that reaches out of the picture makes the sheet fail when the picture is loaded, with the entry and the size of the picture.
4. An entity that names a sheet waits until the sheet and its picture are loaded. The sheet becomes loaded after its picture.
5. A sheet that is used keeps its picture loaded, also when no sprite shows it. When nothing uses the sheet, both are removed after the wait, and are read again when something names the sheet later. A game can hold a sheet.
6. The build step finds the sheets that the scenes name and the pictures that the sheets name, and a game that is given the pack plays from it. A sheet that is wrong stops the build, with the entity that names it.

## Verification

Tests of the file are in `crates/vibe-assets/src/sheet/tests.rs`. Tests of the asset are in `crates/vibe-engine/tests/sheet_assets.rs`, with an app without a window and files in memory behind a reader that a test can make wait.

| Criterion | Test |
|---|---|
| 1 | `req_asset_027_a_sheet_has_a_picture_cells_names_and_lists`, `req_asset_027_a_list_knows_the_frame_of_a_time`, `req_asset_027_a_grid_or_names_alone_are_enough` |
| 2 | `req_asset_027_an_error_names_the_line_the_entry_and_what_is_wrong`, `req_asset_027_times_that_are_no_times_are_refused`, `req_asset_027_a_grid_without_cells_is_refused`, `req_asset_027_what_a_sheet_does_not_have_is_refused_with_its_line`, `req_asset_027_a_sheet_that_is_wrong_fails_once_with_the_reason` |
| 3 | `req_asset_027_what_reaches_out_of_the_picture_is_found_with_its_size`, `req_asset_027_a_sheet_that_is_wrong_fails_once_with_the_reason` |
| 4 | `req_asset_027_an_entity_waits_for_the_sheet_and_its_picture`, `req_asset_027_a_sheet_whose_picture_is_missing_plays_without_it` |
| 5 | `req_asset_027_a_sheet_keeps_its_picture_and_goes_with_it` |
| 6 | `req_asset_027_the_sheet_and_its_picture_go_into_the_pack_of_a_scene`, `req_asset_027_the_build_step_names_the_entity_of_a_sheet_that_is_wrong` |

## Notes

The build step does not compare a sheet with the size of its picture. The game does, when both are loaded.

A sheet whose picture failed is loaded, as a model whose picture failed is (REQ-ASSET-007): its sprites are marked when they show the picture.
