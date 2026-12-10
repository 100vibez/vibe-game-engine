# REQ-ASSET-008: An asset that fails is reported once and is not read again

| Field | Value |
|---|---|
| ID | REQ-ASSET-008 |
| Area | Assets |
| Priority | Medium |
| Status | Implemented |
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

**Criterion 1 is open in one part**, so the status is `Implemented`. A picture of a material fails in the store when its file is missing, cannot be read or does not begin as a picture of a known format. Pixels that are damaged further into the file are found later, when the renderer makes the texture: the renderer reports it once and draws the default texture (criterion 5 holds), but the state of the asset stays `Loaded`. A model and a sky picture are decoded when they are loaded, so for them the criterion holds.

A model without a triangle is loaded. The renderer reports once that it cannot draw it.

Tests: `req_asset_008_*` in `crates/vibe-engine/tests/asset_loading.rs`, in `crates/vibe-engine/tests/render_features/read_once.rs` and in `crates/vibe-assets/src/encoded_image.rs`; `req_asset_006_each_change_of_state_gives_one_event` for criterion 2.
