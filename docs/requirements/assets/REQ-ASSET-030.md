# REQ-ASSET-030: The renderer shows what a store holds when a game changes the store itself

| Field | Value |
|---|---|
| ID | REQ-ASSET-030 |
| Area | Assets |
| Priority | High |
| Status | Implemented |
| Source | Issue #1286; ADR-0013, amendment of 2026-12-26 |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

When a game changes a store of assets itself, by taking an asset out, by putting other data under a handle or by changing the data in place, the store SHALL note it, and the engine SHALL show, light and trace in the next frame that it draws what the store holds then, and SHALL keep no copy made from the data of before.

## Rationale

A store is public: a game can call `Assets::remove`, `insert_with_id`, `get_mut` and `clear`. The renderer keeps copies of the data on the GPU by handle. Before this requirement only the engine's own removal (REQ-ASSET-010) and its reading of a changed file (REQ-ASSET-029) told the renderer. A model that a game took out stayed in the memory of the GPU and in the scene for rays for as long as the game ran, and a mesh that a game shaped in place was drawn as it was first.

REQ-ASSET-010 is about the wait after the last use. This is another statement: what the renderer shows follows the store, whoever changes it.

## Acceptance criteria

1. A store answers whether the data under a handle left it, was replaced or was given out to be changed since a point that the asker noted before. Data put under a handle that had none, and a removal of what was never there, are no such change.
2. The copies of an asset that a game takes out of its store are freed before the next frame is drawn: the meshes of a model, the textures of a picture, the bind groups of the materials that show them, and the mesh in the scene for rays. It is the same for a store that a game clears.
3. Other data under a handle is shown in the next frame that is drawn, for a model, a picture of a material or a sprite and a sky picture, whether the game took the asset out and put it back in one frame, put the data over it or changed it in place. A copy that was still being made from the data of before is not taken. The kept shadow maps of lamps and the scene for rays follow the change.
4. A model that a game puts under the handle of a model that was read from a file shows its own textures, not the picture files of the model before.
5. An asset with a file that a game takes out while something still uses it is read again, as an asset that is used again after its removal (REQ-ASSET-010, criterion 4). A model that is read again uses the pictures of its file once; a picture that its file no longer names stays for the wait of REQ-ASSET-010 from then. A model that a game took out gives up its pictures when its last use ends.
6. A text does not keep the glyphs of a font that left its store or has other data there.
7. The renderer looks at its copies only in a frame before which a store has noted a change. A model that a game changes in every frame costs the making of its own copy in each frame, and no other copy is made again. The store keeps no list of changes, so no number of changes in a frame makes it forget one.

## Verification

| Criterion | Verification |
|---|---|
| 1 | `req_asset_030_*` in `crates/vibe-assets/src/storage/tests.rs` |
| 2, 3 | `req_asset_030_*` in `crates/vibe-engine/src/render/state/scene_objects/freeing/tests/store_changes.rs`; for rays, `req_asset_030_rays_hit_what_the_store_of_models_holds` in `crates/vibe-engine/src/render/state/scene_objects/ray_tests.rs` |
| 4 | `req_asset_030_another_model_under_a_handle_does_not_show_the_picture_files_of_the_one_before` in `crates/vibe-engine/src/asset_stores/tests.rs` |
| 5 | `req_asset_030_*` in `crates/vibe-engine/tests/asset_removal.rs` |
| 6 | `req_asset_030_a_text_does_not_keep_a_font_that_left_its_store` in `crates/vibe-engine/src/render/text/tests.rs` |
| 7 | `req_asset_030_a_model_that_changes_in_every_frame_costs_its_own_copy_only` and `req_asset_030_many_removals_in_a_frame_free_their_copies_and_no_other` in `store_changes.rs`, which prints the time |

## Notes

- **Data that a game made.** A game can put data of its own under the handle of a name that is no file. While the data is there, nothing is read. When the game takes it out while an entity still names it, the engine looks for a file of that name, and the asset becomes failed with the reason that the file is missing. Data under the handle again makes it loaded.
- **Sounds.** A sound reads its store when it starts (`crates/vibe-audio/src/sounds.rs`), so a sound that starts after a change plays what the store holds. A sound that is playing keeps the data that it started with until it ends or is started again; a looped one too. The audio code keeps nothing by handle.
- **The editor.** It has no stores of its own: its thumbnails and previews are made from files and kept by path. The game in its Viewport is this renderer.
- **Not measured.** That the driver has less memory in use after the copies are freed (as in REQ-ASSET-010).
