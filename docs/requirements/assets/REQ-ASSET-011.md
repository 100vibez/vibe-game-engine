# REQ-ASSET-011: A game can keep an asset loaded without an entity

| Field | Value |
|---|---|
| ID | REQ-ASSET-011 |
| Area | Assets |
| Priority | Medium |
| Status | Verified |
| Source | Issue #346; decision 12 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

A game SHALL be able to hold an asset by its name, so that it is loaded and stays loaded while no entity uses it.

## Rationale

A game knows what it will need: the models of the next level, the picture of an effect that is spawned often. With REQ-ASSET-010 alone, such an asset is loaded when its first entity appears and removed when its last entity goes.

## Acceptance criteria

1. A system can hold an asset by name. It gets the handle.
2. An asset that is held is loaded, with no entity that names it.
3. An asset that is held is not removed by REQ-ASSET-010.
4. A system can end the hold. From then on REQ-ASSET-010 applies, with its wait.
5. Two holds of one asset need two ends.
6. A hold of a name whose file is missing gives a handle, and the state of the asset is failed.

## Verification

Tests named `req_asset_011_*` in `vibe-engine`, with a reader that counts and a clock that the test sets.

## Notes

### As built (issue #406)

The resource `AssetHolds` holds an asset: `hold` takes the table of names and a name, and gives the handle. The type of the handle says which kind of asset the name is: `GltfScene` for a model, `EncodedImage` for a picture of a material, `HdrImage` for a sky picture. `end` takes the handle and ends one hold. `count` gives the number of holds of a handle.

A hold is a use of REQ-ASSET-010. The engine counts new holds and ended holds in the phase `Derive`, before it loads, so a held asset starts to load in the frame of the hold. A model that is held is loaded with the pictures of its file. The renderer makes its copies when the first entity uses the asset, not at the hold.

An end without a hold changes nothing.

Tests: `crates/vibe-engine/tests/asset_removal.rs`.
