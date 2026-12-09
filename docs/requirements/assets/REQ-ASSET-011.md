# REQ-ASSET-011: A game can keep an asset loaded without an entity

| Field | Value |
|---|---|
| ID | REQ-ASSET-011 |
| Area | Assets |
| Priority | Medium |
| Status | Proposed |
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
