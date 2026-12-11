# REQ-EDITOR-064: The tile of a model in the Assets pane shows a picture of the model

| Field | Value |
|---|---|
| ID | REQ-EDITOR-064 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #186; issue #57 |
| Crates | `vibe-editor` |

## Requirement

The tile of a model file in the Assets pane SHALL show a picture of the model, prepared without holding up the interface, and SHALL show the square of its kind until the picture is ready and when the file cannot be read.

## Rationale

A picture tells models apart faster than a name, as it does for images (REQ-EDITOR-019). The code that draws a model into a small picture exists since the old interface, but nothing called it after the port to egui, because the shell has no GPU of its own.

## Acceptance criteria

1. The tile of a `.gltf` or `.glb` file shows its picture, fitted to the tile, once it is ready; until then it shows the square of its kind. The picture's accessible name is "Thumbnail of" and the file name.
2. The model is seen upright, with its Y axis up, from the front right and a little from above.
3. The file is read on a background thread, one file at a time. The picture is drawn with the GPU of the window, at most one in a frame.
4. Pictures are kept in the project's cache folder (`.vibe/Cache/thumbnails/`) and shown from there while the model file is unchanged, also when no GPU is lent to the interface.
5. A file that cannot be read keeps the square of its kind, is not read again until Refresh, and does not stop the pictures of other models.
6. Without a GPU and without a kept picture, the tile shows the square, and no model file is read.

## Verification

Tests with `egui_kittest` in `crates/vibe-editor/tests/model_thumbnails.rs`, named `req_editor_064_*`. They lend a GPU, or a software driver, to the shell as the window does. A unit test of the background thread is in `crates/vibe-editor/src/model_loader.rs`. That the files are read one at a time (criterion 3) is checked by `req_editor_064_models_are_read_one_at_a_time`: a model file changed while the one before it waits to be drawn is read as changed. That at most one picture is drawn in a frame is checked by `req_editor_064_at_most_one_picture_is_drawn_in_a_frame`, which counts the pictures written to the cache folder after each frame in which the GPU is lent.

## Notes

The window lends its GPU once per frame through `EditorShell::render_model_thumbnails`; the shell itself still needs none, so its other tests run without one. The picture is 128 by 128 pixels and shows the first primitive of the first mesh of the file only, in its base colour or base colour texture, without the transforms of the file's nodes. A model of several parts is therefore shown by one part. A complete picture belongs with the engine's renderer in the editor (REQ-EDITOR-068, issue #321).

The camera of the old code looked at the model from behind and from the side, with the Z axis of the model down. It was written for files whose vertices have the Z axis up, which a glTF file does not have.
