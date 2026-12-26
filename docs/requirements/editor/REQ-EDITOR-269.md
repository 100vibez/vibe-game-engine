# REQ-EDITOR-269: During Play in the Viewport, a changed file of the project's content reaches the game

| Field | Value |
|---|---|
| ID | REQ-EDITOR-269 |
| Area | Editor |
| Priority | High |
| Status | Implemented |
| Source | Issue #924; ADR-0115, step 5; ADR-0120, "Step 5: assets read again". Criterion 5: issue #1465, accepted with the merge of its pull request |
| Crates | `vibe-editor` |

## Requirement

While Play shows the game in the Viewport, the editor SHALL look at the files of the project's content folders twice a second and SHALL send the game `ToGame::AssetChanged` with the name of each file that was changed or added, once the file is the same at two looks in a row.

## Rationale

ADR-0115 decided that the editor looks at the times of the files of the project's content, as the build in the background looks at the sources (ADR-0114), and tells the game. A painter who saves a texture in another program sees it in the running game within a second, without Stop and Play. A file is told only once it stopped changing, so that the game does not read a file that is half written.

## Acceptance criteria

1. A file of a content folder that is changed or added during Play is told to the game by its name in the project's folder, with `/` between the folders (`Content/Textures/wall.png`), within about a second.
2. A change of the import settings beside a file (`wall.png.vmeta`) tells the game the file that they are the settings of.
3. Files outside the content folders, and hidden files and folders, are not told; a file is told once for each change. The folders are those in which the engine finds assets (REQ-ASSET-014, criterion 14), so a linked folder is one of them, and its files have the name with the link in it.
4. The look ends with Play; with the game in a window of its own nothing is looked at.
5. A `.vmeta` file of the content that is made, changed, moved or removed during Play has the game read the identities again (REQ-CORE-026, criterion 5), once for each look that finds such a change, and before the files of that look are told.

## Verification

| Criterion | Verification |
|---|---|
| 1, 2, 3, 5 | `req_editor_269_a_changed_file_of_the_content_is_told_to_the_game_once_it_settled` in `crates/vibe-editor/tests/play_game/changed_files.rs`, with a game that writes what it gets; `req_editor_269_a_file_is_named_by_its_path_in_the_project` and `req_editor_269_the_files_of_a_linked_folder_are_seen` in `crates/vibe-editor/src/session/content_watch.rs` |
| 4 | By inspection of `ViewportGame` in `crates/vibe-editor/src/session/viewport_game.rs`, which owns the watch, and of `ContentWatch`, whose thread ends when it is dropped |

The game's side is REQ-CORE-026 and REQ-ASSET-029.
