# REQ-EDITOR-130: The Assets pane does not list files that belong to another file

| Field | Value |
|---|---|
| ID | REQ-EDITOR-130 |
| Area | Editor |
| Priority | Medium |
| Status | Verified |
| Source | Issue #667; `docs/editor/design.md`, "Assets" |
| Crates | `vibe-editor` |

## Requirement

The Assets pane SHALL leave out of its tree, grid, list and search the files that only serve another file: the buffers that a glTF model names beside it, and the asset registry's `.vmeta` files.

## Rationale

Each model of the demo project showed its `.bin` buffer as a tile of its own, of the kind File, next to the model. A buffer means nothing without its model and cannot be used alone; listing it doubles the tiles of a folder of models and invites deleting or moving one half of a model.

## Acceptance criteria

1. A file that a `.gltf` file in the same folder names in its `buffers` by a relative URI, with `%XX` escapes decoded, is not listed.
2. A `.bin` file that no `.gltf` file beside it names is listed. A buffer given inline (`data:`), by an absolute URI or by a path that leaves the model's folder hides no file.
3. The images that a model names stay listed: they are textures of their own.
4. Names ending in `.vmeta`, and names that start with a dot, are not listed (REQ-EDITOR-016).

## Verification

`req_editor_130_the_buffer_of_a_gltf_model_is_not_listed` in `crates/vibe-editor/src/shell/assets/tests.rs` scans a folder with a model, its buffer, a buffer of no model and a model with an inline buffer. `req_editor_130_uris_are_decoded_and_kept_inside_the_folder` and `req_editor_130_buffers_and_images_are_read_from_the_json` in `crates/vibe-editor/src/gltf_uris.rs` check the reading of the URIs.

## Notes

A buffer in another folder than its model is listed: finding it would mean reading every `.gltf` of the project for each folder. The models of the demo keep their buffers beside them.
