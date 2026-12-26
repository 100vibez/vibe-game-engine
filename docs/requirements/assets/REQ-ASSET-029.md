# REQ-ASSET-029: An asset whose file changed is read again into the same handle

| Field | Value |
|---|---|
| ID | REQ-ASSET-029 |
| Area | Assets |
| Priority | High |
| Status | Implemented |
| Source | Issue #924; ADR-0115, step 5; ADR-0120, "Step 5: assets read again" |
| Crates | `vibe-engine` |

## Requirement

When a running game is told that the file of one of its assets changed, it SHALL read and decode the file again away from its frames, put what it read in place of the asset in the same handle, and the renderer SHALL drop its copies of the asset, so that the next pictures show the new file; a file that cannot be read SHALL leave the asset as it was, with a warning.

## Rationale

Assets were read once (REQ-ASSET-005): a picture or a model changed on the disk reached the game only at its next start. ADR-0115 decided that the game in the editor's Viewport reads such a file again into the same handle. The entities name the asset by its handle, so nothing of the world changes: the store holds new data, and the renderer, which keeps a copy of each model and picture on the GPU by its handle, drops the copy and makes it again from the store. A file that is being written, or that a tool wrote wrong, must not take away what the game shows.

## Acceptance criteria

1. A picture whose file changed is in its store with the data of the new file, under the same handle; a sprite and a material that show it show the new picture in the next frames.
2. A model whose file changed is in its store with the meshes of the new file, under the same handle, and an entity that shows it shows the new mesh. The pictures that the new file names as files of their own are loaded, and the model uses them in place of those of before (REQ-ASSET-010).
3. A file that cannot be read or decoded keeps the asset as it was, loaded and drawn, and gives one warning that names the file and the reason; the renderer keeps its copies.
4. An asset that had failed is loaded when its file is mended and read again.
5. A file that the game has no loaded or failed asset of is passed over.
6. Models, pictures of materials and sprites, sky pictures and sounds are read again; a sound that starts after the change plays the new file. Fonts, sheets and the tiles of tile maps are not read again. So one of those that failed for an unknown identity stays failed until the next start, also when its `.vmeta` is there again.

## Verification

| Criterion | Verification |
|---|---|
| 1, 2 | `req_asset_029_a_sprite_shows_the_picture_whose_file_changed`, `req_asset_029_a_material_shows_the_picture_whose_file_changed` and `req_asset_029_a_model_whose_file_changed_shows_its_new_mesh` in `crates/vibe-engine/src/render/state/scene_objects/reload_tests.rs`, which draw and read the picture |
| 1, 3, 4, 5 | `req_asset_029_*` in `crates/vibe-engine/src/asset_reload/tests.rs` |
| 2 (pictures of the model), 6 | By inspection of `put` and `rereading` in `crates/vibe-engine/src/asset_reload.rs` |

The whole is judged with screenshots of the editor playing the demo's Courtyard while a texture of its walls is replaced with a recoloured copy and put back.

## Notes

The game's side of the channel is REQ-CORE-026, the editor's REQ-EDITOR-269. A game in its own window, and a shipped game, are not told of changed files.
