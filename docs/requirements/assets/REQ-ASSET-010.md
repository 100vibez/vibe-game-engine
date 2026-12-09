# REQ-ASSET-010: An asset that nothing uses is removed after a stated wait

| Field | Value |
|---|---|
| ID | REQ-ASSET-010 |
| Area | Assets |
| Priority | High |
| Status | Proposed |
| Source | Issue #346; decisions 11 and 12 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

The engine SHALL remove the data of an asset that nothing has used for a stated wait.

## Rationale

No map of the renderer loses an entry while the program runs. A game that changes scenes grows until it stops. REQ-SCENE-025 lets a running game remove a scene, and removing it should give memory back.

## Acceptance criteria

1. A use of an asset is a component that names it, on an entity that exists, or a hold of REQ-ASSET-011.
2. When an asset has had no use for the whole wait, its data leaves the store and the renderer frees its copy.
3. When an asset is used again before the wait is over, it is kept and its file is not read again.
4. When an asset is used again after it was removed, it is read again and becomes loaded again.
5. The wait is a setting that a game can change. Its default is stated in the documentation of the setting. A wait of zero removes at the end of the frame in which the last use ended.
6. All removals of a frame happen at one point of the frame.
7. Despawning an entity ends its uses, in the same way as removing the component.
8. A handle that a game kept after the asset was removed answers that the asset is not loaded. It does not answer for another asset.

## Verification

Tests named `req_asset_010_*` in `vibe-engine`, with a reader that counts, a clock that the test sets, and the count of entries in the store. That the renderer frees its copy is tested on the maps of the renderer where a test can reach them, and inspected otherwise.

## Notes

The wait avoids reading again what a change of scene removes and adds.

A handle does not count its copies (decision 11). So a handle in a component of a game, with no name beside it, does not keep an asset. A game that wants that uses REQ-ASSET-011.
