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
3. The tiles of folders, models, scenes and other files show the square of their kind: Folder, Model, Scene or File.
4. Refresh reads the pictures again from the files.
5. The picture of the pane with a thumbnail matches a stored snapshot.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/assets.rs`, named `req_editor_019_*`. The snapshot is `tests/snapshots/assets_pane.png`.

## Notes

Models get no picture yet. The old interface rendered them with its own wgpu device; that renderer is still in the crate (`mesh_thumbnails.rs`) but nothing creates it, because the shell has no GPU device of its own. An image that cannot be decoded keeps the square of its kind.
