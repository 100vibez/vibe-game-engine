# REQ-ASSET-008: An asset that fails is reported once and is not read again

| Field | Value |
|---|---|
| ID | REQ-ASSET-008 |
| Area | Assets |
| Priority | Medium |
| Status | Verified |
| Source | Issue #346; decision 10 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

The engine SHALL report the failure of an asset once, with its name and the reason, and SHALL not read the asset again.

## Rationale

The renderer does this today for the files it loads: it writes one line to the log and remembers the failure. The behaviour is kept when loading moves out of the renderer, and it is stated so that it is not lost.

## Acceptance criteria

1. A file that is missing, cannot be read or cannot be decoded sets its asset to failed. The program goes on.
2. One line is written to the log for the asset, with the name and the reason. It is written once, however many entities use the asset and however many frames pass.
3. A failed asset is not read again while the program runs.
4. An entity whose model failed is not drawn. Other entities are drawn.
5. A texture that failed is replaced by the default texture of its kind, and the entity is drawn.

## Verification

Tests named `req_asset_008_*` in `vibe-engine`, with a reader that counts and that fails for a name. Criterion 2 is tested by counting the events of REQ-ASSET-006 and by an inspection of the log. Criteria 4 and 5 are tested on a picture that the renderer draws: nothing is at the place of the model, and the entity with the failed texture has the colour of its material.

## Notes

Loading a changed file again while the game runs is not decided (ADR-0013, "Not decided here"). When it comes, it is the one way for a failed asset to be read again.

### As built (issue #383)

The loading code writes the line to the log when it sets the state `Failed`, and it does not touch an asset whose state is not `NotLoaded`. So the line is written once and the file is read once.

A picture of a material fails in the store when its file is missing, cannot be read or does not begin as a picture of a known format. A model and a sky picture are decoded when they are loaded.

### A picture that is damaged further in (issue #408)

The pixels of a picture of a material are decoded by the renderer, on its threads, when it makes the textures. So a file that begins as a picture and is damaged further in is `Loaded` first. When the renderer finds the damage, it tells the loading code. The loading system sets the asset to `Failed` at its point of the next frame, writes the one line to the log and sends `AssetFailed`. The mark `FailedAssets` follows on every entity that names the picture. The renderer draws the default texture and does not ask again. `HeadlessRenderer`, whose world has no systems, sets the state when it has drawn the frame.

So for such a file a game gets `AssetLoaded` and, some frames later, `AssetFailed`. A picture that no entity draws is never decoded, and stays `Loaded`: a held picture (REQ-ASSET-011), or one in a program without a window.

Decoding every picture when it is loaded would find the damage at once. It was not chosen: every picture would be decoded twice, and the renderer does not decode a picture at all when its compressed textures are kept from an earlier run.

A picture inside the file of a model that cannot be decoded is reported once by the renderer and replaced by the default texture. Its asset is the model, which stays `Loaded`.

A model without a triangle is loaded. The renderer reports once that it cannot draw it.

Tests: `req_asset_008_*` in `crates/vibe-engine/tests/asset_loading.rs`, in `crates/vibe-engine/tests/render_features/read_once.rs`, in `crates/vibe-engine/src/asset_loading/tests.rs` and in `crates/vibe-assets/src/encoded_image.rs`; `req_asset_006_each_change_of_state_gives_one_event` for criterion 2.
