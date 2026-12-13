# REQ-EDITOR-019: Image files show a picture of the image in the Assets pane

| Field | Value |
|---|---|
| ID | REQ-EDITOR-019 |
| Area | Editor |
| Priority | Low |
| Status | Verified |
| Source | Issue #70; `docs/decisions/ADR-0002-editor-ui-toolkit.md` |
| Crates | `vibe-editor` |

## Requirement

The tile of an image file in the Assets pane SHALL show a reduced picture of the image, prepared without holding up the interface; the tile of any other file or folder SHALL show a square in the colour of its kind with the kind's name.

## Rationale

A picture tells textures apart faster than a name. The old interface prepares thumbnails but draws each one as a single square of the image's average colour, which does not show the image.

## Acceptance criteria

1. The tile of a `.png`, `.jpg` or `.jpeg` file shows its picture, fitted to the tile, once it is ready; until then it shows the square of its kind. The picture's accessible name is "Thumbnail of" and the file name.
2. Pictures are decoded on a background thread, and at most eight are asked for in one frame. They are kept in the project's cache folder (`.vibe/Cache/thumbnails/`) and read from there while the image is unchanged.
3. The tiles of folders, scenes and other files show the square of their kind: Folder, Scene or File. The tile of a model shows the square, Model, until it has a picture (REQ-EDITOR-064).
4. Refresh reads the pictures again from the files.
5. The picture of the pane with a thumbnail matches a stored snapshot.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/assets/main.rs`, named `req_editor_019_*`. The snapshot is `tests/snapshots/assets_pane.png`.

`crates/vibe-editor/tests/assets/thumbnails.rs` checks criterion 2 and criterion 4 through the project's cache folder, the frames and the textures that egui holds: `req_editor_019_pictures_are_made_on_a_background_thread`, `req_editor_019_a_picture_is_read_from_the_cache_folder_while_the_image_is_unchanged` and `req_editor_019_refresh_reads_the_pictures_again_from_the_files`. An image counts as unchanged while its time and its length are those that it had when its picture was asked for (#592): `req_editor_019_an_image_that_changed_in_the_same_moment_is_read_again` and `req_editor_019_an_older_file_in_the_place_of_the_image_is_read_again`.

The limit of eight requests in one frame is checked by `req_editor_019_at_most_eight_pictures_are_asked_for_in_a_frame_of_two_passes`, a unit test in `crates/vibe-editor/src/shell/assets/thumbnails.rs`. It runs one frame of egui in two passes, which a test through `egui_kittest` cannot do: its harness runs at least two frames when it starts (#491).

## Notes

The pictures of models are REQ-EDITOR-064. An image that cannot be decoded keeps the square of its kind.
