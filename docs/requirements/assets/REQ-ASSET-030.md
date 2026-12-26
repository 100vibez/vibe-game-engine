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

When a game changes a store of assets itself, by taking an asset out, by putting other data under a handle or by changing the data in place, the store SHALL note it. The renderer SHALL free its copies of an asset that has no data any more before it draws the next frame. For an asset that has other data, it SHALL show, light and trace the new data from the frame in which its copy of that data is ready, SHALL draw the asset with the copy of before in every frame until then, and SHALL keep no copy of the data of before after that.

## Rationale

A store is public: a game can call `Assets::remove`, `insert_with_id`, `get_mut` and `clear`. The renderer keeps copies of the data on the GPU by handle. Before this requirement only the engine's own removal (REQ-ASSET-010) and its reading of a changed file (REQ-ASSET-029) told the renderer. A model that a game took out stayed in the memory of the GPU and in the scene for rays for as long as the game ran, and a mesh that a game shaped in place was drawn as it was first.

REQ-ASSET-010 is about the wait after the last use. This is another statement: what the renderer shows follows the store, whoever changes it.

No frame waits for a copy (REQ-ASSET-009), and a thing that is missing from one frame is a fault that a player sees: the model blinks and its shadow jumps twice. So an asset that still has data is drawn with the copy of before while threads make the copy of the new data.

## Acceptance criteria

1. A store answers whether the data under a handle left it, was replaced or was given out to be changed since a point that the asker noted before. Data put under a handle that had none, and a removal of what was never there, are no such change.
2. The copies of an asset that a game takes out of its store are freed before the next frame is drawn: the meshes of a model, the textures of a picture, the bind groups of the materials that show them, and the mesh in the scene for rays. It is the same for a store that a game clears.
3. Other data under a handle leaves no frame without the asset, whether the game took the asset out and put it back before a frame was drawn, put the data over it or changed it in place:
   - A model, the picture of a material and the picture of a sprite are drawn with the copy of before until the copy of the new data is ready, and with that one from the frame that takes it. A copy that is asked for in one frame is taken in the next frame at the earliest. Where every frame waits for its copies (the renderers for tests and tools), it is the same frame.
   - What is drawn of a model is one thing: the meshes, the materials and the pictures of the same data, never those of the new data with those of before.
   - A copy that arrives is shown also when the asset has changed again meanwhile, and the copy of the newest data is asked for then. So an asset that changes in every frame is drawn in every frame, some frames behind.
   - A copy that threads make of an asset is not taken when the asset had no data in a frame since they began.
   - When the copy of the new data cannot be made, the copy of before is not drawn on: a texture whose new picture cannot be decoded, or that does not fit into the memory of the GPU, is missing as on a first load.
   - A sky picture and the glyphs of a font are made in the frame itself, and show the new data in the first frame after the change.
   - The kept shadow maps of lamps and the scene for rays follow what is drawn.
4. A model that a game puts under the handle of a model that was read from a file shows its own textures, not the picture files of the model before.
5. An asset with a file that a game takes out while something still uses it is read again, as an asset that is used again after its removal (REQ-ASSET-010, criterion 4). A model that is read again uses the pictures of its file once; a picture that its file no longer names stays for the wait of REQ-ASSET-010 from then. A model that a game took out gives up its pictures when its last use ends.
6. A text does not keep the glyphs of a font that left its store or has other data there.
7. The renderer looks at its copies only in a frame before which a store has noted a change. Of an asset that a game changes in every frame one copy is on its way at a time: when it is taken, the next is asked for. No copy of another asset is made again, with one exception: a model whose glass, or whose roughness that is combined with a picture inside the model, comes from a picture file is made again as a whole when that file's picture changes. The store keeps no list of changes, so no number of changes in a frame makes it forget one. What a store answers names the store itself, so every copy made from one store is out of date when a game puts another in its place, whether the other was filled before or after the renderer last looked.
8. A file that is still being read does not replace data that a game put under its handle after the reading began: what was read is dropped, also when the file could not be read, and also for a model that was read and waits for the pictures of its file. A picture that the renderer could not decode is not set to failed when it has other data by then.

## Verification

| Criterion | Verification |
|---|---|
| 1 | `req_asset_030_*` in `crates/vibe-assets/src/storage/tests.rs` |
| 2 | `req_asset_030_the_copies_of_an_asset_that_a_game_removes_are_freed` in `crates/vibe-engine/src/render/state/scene_objects/freeing/tests/store_changes.rs`; for rays, `req_asset_030_rays_hit_what_the_store_of_models_holds` in `crates/vibe-engine/src/render/state/scene_objects/ray_tests.rs` |
| 3 | In frames that do not wait: `req_asset_030_*` in `freeing/tests/store_changes/running.rs` (the table of objects) and in `crates/vibe-engine/src/render/state/scene_objects/reload_tests/store_changes.rs` (the picture: a material, a sprite, and a model with a picture inside its data, changed once and in every frame). A copy that cannot be made: `req_asset_030_a_texture_of_before_does_not_stay_when_the_new_one_cannot_be_made` in `crates/vibe-engine/src/render/textures/renewal.rs`. In frames that wait: `req_asset_030_other_data_under_a_handle_is_shown_in_the_next_frame` and the test of the sky in `store_changes.rs` |
| 4 | `req_asset_030_another_model_under_a_handle_does_not_show_the_picture_files_of_the_one_before` in `crates/vibe-engine/src/asset_stores/tests.rs` |
| 5 | `req_asset_030_*` in `crates/vibe-engine/tests/asset_removal.rs` |
| 6 | `req_asset_030_a_text_does_not_keep_a_font_that_left_its_store` in `crates/vibe-engine/src/render/text/tests.rs` |
| 7 | `req_asset_030_a_model_that_changes_in_every_frame_is_drawn_in_every_frame` in `running.rs`; `req_asset_030_a_model_that_changes_in_every_frame_costs_its_own_copy_only` and `req_asset_030_many_removals_in_a_frame_free_their_copies_and_no_other` in `store_changes.rs`, which prints the time; `req_asset_030_a_store_in_the_place_of_another_repeats_no_number` and `req_asset_030_a_store_that_was_filled_before_is_new_for_a_reader_of_another` in `crates/vibe-assets/src/storage/tests.rs`; `req_asset_030_the_renderer_sees_a_store_that_a_game_filled_at_its_start` in `crates/vibe-engine/src/asset_stores/tests.rs` |
| 8 | `req_asset_030_*` in `crates/vibe-engine/tests/asset_store_changes.rs`: a picture whose file is read, one whose file cannot be read, and a model that waits for its pictures. For the renderer's report, `req_asset_030_a_picture_is_not_reported_for_data_that_it_no_longer_has` in `running.rs` and `req_asset_030_a_picture_is_not_failed_for_data_that_a_game_has_replaced` in `crates/vibe-engine/src/asset_loading/tests.rs` |

## Notes

- **Data that a game made.** A game can put data of its own under the handle of a name that is no file. While the data is there, nothing is read. When the game takes it out while an entity still names it, the engine looks for a file of that name, and the asset becomes failed with the reason that the file is missing. Data under the handle again makes it loaded, but the renderer draws it only when something else makes its table of objects again (finding #1432, which is older than this requirement).
- **Outside this requirement.** It is about the renderer. Two other parts keep something made from an asset and follow a change of its data by requirements of their own: the collider shapes that are cooked from a model (REQ-PHYS-027, criterion 7), and the colliders of a tile layer (REQ-PHYS-029, criterion 9). A model whose texture a game points at another picture file by changing the path in place gets no texture for it: the engine does not load the newly named file. The engine's own reading of a changed file (REQ-ASSET-029) still drops the copies at once, so there the asset is missing until its new copy arrives (finding #1433).
- **A limit of the new code.** A new copy of a model that waits for its textures moves on only when an entity draws the model; if the last such entity goes meanwhile, both copies stay until the asset leaves its store or is drawn again (finding #1434).
- **Two assets changed in one frame.** Each is shown when its own copy is ready, so they can appear in different frames: a material can show a new colour picture with the normal map of before for some frames. Criterion 3 is about the parts of one asset.
- **How long the copy of before is drawn.** As long as threads need for the new copy, and one frame at the least: a copy that is asked for in one frame is taken in the next at the earliest. A model with pictures inside its data has them decoded, made smaller and compressed again, which takes as long as when the model was first shown. The amendment of ADR-0013 has the times of the tests.
- **Sounds.** A sound reads its store when it starts (`crates/vibe-audio/src/sounds.rs`), so a sound that starts after a change plays what the store holds. A sound that is playing keeps the data that it started with until it ends or is started again; a looped one too. The audio code keeps nothing by handle.
- **The editor.** It has no stores of its own: its thumbnails and previews are made from files and kept by path. The game in its Viewport is this renderer.
- **Not measured.** That the driver has less memory in use after the copies are freed (as in REQ-ASSET-010).
