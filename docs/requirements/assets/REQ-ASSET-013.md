# REQ-ASSET-013: A game that is given a pack reads its assets from it, by the same names

| Field | Value |
|---|---|
| ID | REQ-ASSET-013 |
| Area | Assets |
| Priority | Medium |
| Status | Verified |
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

### As built (issue #451)

**The setting** is `Game::asset_pack(pack, index)` for two files and `Game::asset_pack_bytes(pack, index)` for bytes in memory (criteria 1 and 7). When the game is put together, the engine opens the pack and inserts a reader of it as the resource `AssetReader`, in place of one that the game gave. A program without `Game` makes the reader itself, with `AssetReader::of_pack_files` or `AssetReader::of_pack_bytes`.

**By the same names** (criteria 1, 2, 4 and 5). The systems of loading are not changed: they ask the reader for the file of an asset under the asset root. The reader of a pack takes the root off, brings the rest to its one spelling and finds the asset by `guid_of_name` (REQ-ASSET-012). So the root that the game named still counts, and a file that a model names is found in the same way. A name that the pack does not have is an error that names the asset and the pack, and the asset is failed with that reason. A path that is absolute and outside the root is not in a pack.

**States, events, marks and the budget** (criteria 3 and 6) are those of files because the same systems and threads do the work; only the reader differs. One thread at a time reads from the pack; decompressing and checking run outside that lock.

**A damaged pack** (criterion 8). The reader checks each asset when it reads it: the sizes of the chunk against those of the index, and the bytes against the hash that the chunk has for them. An asset that fails the check is failed with a reason that says that it is damaged, and the other assets of the pack are loaded. A pack whose header is not valid, or whose index is of another build or does not fit the hash in the pack, cannot be opened: this is written to the log once, and every asset fails with a reason that names the pack. No file is read in its place.

**Different from "Verification".** The existing tests of loading, states and the budget were not run a second time with a pack. New tests cover the same ground with a pack: the states and the data, the events, the marks, a budget of zero, and a model with a picture of its own. That reading is off the main thread is not tested with a pack: the pack reader cannot be made to wait as the reader of the other tests can. It is the same system as for files.

Not built: a scene file is not read from the pack (REQ-SCENE-031), and nothing tells a game apart from the failed assets that its pack could not be opened.

Tests: `crates/vibe-engine/tests/asset_pack.rs` and `crates/vibe-assets/tests/pack_read.rs`.
