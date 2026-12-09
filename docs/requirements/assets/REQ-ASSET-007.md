# REQ-ASSET-007: An entity whose assets are not all loaded is marked

| Field | Value |
|---|---|
| ID | REQ-ASSET-007 |
| Area | Assets |
| Priority | Medium |
| Status | Proposed |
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

Tests named `req_asset_007_*` in `vibe-engine`, with a reader that the test opens and closes, so that an asset stays in the state loading for as many frames as the test wants.

## Notes

Decision 9 of ADR-0013 names this mark as the way for a game to wait: it shows its world when no entity has the waiting mark.

An entity can have both marks, when one of its assets failed and another is still loading.
