# REQ-ASSET-013: A game that is given a pack reads its assets from it, by the same names

| Field | Value |
|---|---|
| ID | REQ-ASSET-013 |
| Area | Assets |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #447; line 7 of `docs/decisions/ADR-0013-assets.md`; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

A game that is given an asset pack SHALL read every asset from it, by the names that it uses for files.

## Rationale

Decision 2 of ADR-0013 keeps one table from name to handle so that packs need no second mechanism. A game names its assets in components and in scenes. If a shipped game had to name them in another way, its scenes would differ between development and shipping.

## Acceptance criteria

1. A game is given a pack by a setting. Every asset is then read from the pack, and no file under the asset root is opened.
2. A game without that setting reads files as today. No component, scene or system of the game changes between the two.
3. The state of an asset, its events and the marks on entities (REQ-ASSET-005 to 008) behave the same with a pack as with files.
4. A name that the pack does not have makes the asset failed, with an error that names the asset and the pack (REQ-ASSET-008). The file is not read in its place.
5. A file that a model names as a file of its own is read from the pack too.
6. Reading from the pack runs off the main thread and within the budget, as reading a file does (REQ-ASSET-009).
7. The pack can be given as a file and as bytes in memory.
8. A pack that is cut short or changed is an error of the asset that is read, by the hashes of the pack, and not wrong data.

## Verification

Tests named `req_asset_013_*` in `vibe-engine`: the tests of loading, of states and of the budget run a second time with a pack that the test builds first, and with a reader of files that fails the test when it is called; a missing name; a pack with one byte changed.

## Notes

The engine reads the bytes of an asset through one reader (`AssetReader`). A pack is expected to be another reader, so that the systems of loading do not change.

One pack is enough here. Several packs, and one that replaces assets of another, are not part of this requirement.
