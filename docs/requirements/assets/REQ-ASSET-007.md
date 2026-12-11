# REQ-ASSET-007: An entity whose assets are not all loaded is marked

| Field | Value |
|---|---|
| ID | REQ-ASSET-007 |
| Area | Assets |
| Priority | Medium |
| Status | Verified |
| Source | Issue #346; decision 10 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine` |

## Requirement

The engine SHALL keep a mark on each entity that names an asset that is not loaded, and a second mark on each entity that names an asset that failed.

## Rationale

The state of REQ-ASSET-005 answers for an asset. A game more often asks about entities: "is everything of this scene ready to be shown". Without a mark it would look up every handle of every entity in every frame.

## Acceptance criteria

1. An entity that names at least one asset that is loading has the waiting mark.
2. The waiting mark is removed in the frame in which the last of its assets leaves the state loading.
3. An entity that names at least one asset that failed has the failed mark.
4. An entity that names no asset, or only assets that are loaded, has neither mark.
5. An entity gets its mark in the same frame as its handle component, so that a query in the phase `Collect` or later never finds an entity with an asset that is not loaded and without a mark.
6. When the name in a component changes, the marks follow the new asset.
7. A query can use each mark as a filter.
8. When no state and no name changed in a frame, no mark is added or removed.

## Verification

Tests named `req_asset_007_*` in `vibe-engine`. Until loading leaves the main thread (REQ-ASSET-009) the loading system never leaves an asset in the state loading at the end of a frame. So a test sets that state in the store by hand before an entity names the asset, and gives the data some frames later. The test with a reader that the test opens and closes comes with REQ-ASSET-009.

## Notes

Decision 9 of ADR-0013 names this mark as the way for a game to wait: it shows its world when no entity has the waiting mark.

An entity can have both marks, when one of its assets failed and another is still loading.

### As built (issue #383)

The marks are the components `WaitingForAssets` and `FailedAssets` of `vibe-engine`. The system `mark_entities` in `crates/vibe-engine/src/asset_marks.rs` runs in the phase `Derive`, after the loading system.

It looks at the entities whose handle components were written or removed in the frame. In a frame in which an asset changed its state it also looks at the entities that have the waiting mark.

The marks look at the assets in the handle components of the entity. The pictures that the file of a model names are not among them: an entity whose model is loaded has no mark, also when one of those pictures failed.

Tests: `crates/vibe-engine/tests/asset_marks.rs`.

### As built (issue #388)

A model becomes loaded when the pictures that its file names are loaded or failed (REQ-ASSET-009). So an entity with the waiting mark for its model keeps it until those pictures are done. A picture of a model that failed still gives no failed mark.

The test with a reader that the test opens and closes is `req_asset_009_frames_go_on_while_a_file_is_read` in `crates/vibe-engine/tests/asset_budget.rs`.

### As built (issue #391)

The marks follow the stores, as before. The renderer makes its copies of a loaded asset on threads (REQ-ASSET-009), so an entity can be without a mark some frames before its asset is in the picture. `AssetQueue::copying` counts the copies that are still made, for a game that waits for the picture and not only for the data.
