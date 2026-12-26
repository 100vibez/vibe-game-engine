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

Tests named `req_asset_013_*` in `crates/vibe-engine/tests/asset_pack.rs` and `crates/vibe-assets/tests/pack_read.rs`. Each builds its pack first.

- Criteria 1, 4 and 5: `req_asset_013_every_asset_is_read_from_the_pack_and_no_file_of_the_root`. The asset root has files of the same names with other content, and none of them is read. Criterion 4 also: `req_asset_013_a_missing_name_is_an_error_that_names_the_asset`.
- Criterion 2: the tests of loading without a pack, in `crates/vibe-engine/tests/asset_loading.rs`. The tests with a pack use the same components and systems.
- Criterion 3: `req_asset_013_states_events_and_marks_are_those_of_files`.
- Criterion 6: `req_asset_013_frames_go_on_while_the_pack_is_read` puts the reader of the pack that the game made behind a gate that the test opens: while it is closed, frames go on and the asset is loading, and the pack is read on a thread other than the one of the frames. The budget: `req_asset_013_a_budget_of_zero_takes_one_asset_in_each_frame`. Several threads read from one pack in `req_asset_013_threads_read_from_one_pack_in_files`.
- Criterion 7: `req_asset_013_the_pack_is_given_as_files`. The other tests of `asset_pack.rs` give the pack as bytes in memory.
- Criterion 8: `req_asset_013_a_changed_asset_fails_and_the_others_load`, `req_asset_013_a_pack_that_is_cut_short_fails_the_asset`, `req_asset_013_a_changed_byte_is_an_error_and_not_other_data`, `req_asset_013_an_index_of_another_build_is_refused` and `req_asset_013_a_pack_that_cannot_be_opened_fails_every_asset`.

## Notes

The engine reads the bytes of an asset through one reader (`AssetReader`). A pack is expected to be another reader, so that the systems of loading do not change.

One pack is enough here. Several packs, and one that replaces assets of another, are not part of this requirement.

### As built (issue #451)

**The setting** is `Game::asset_pack(pack, index)` for two files and `Game::asset_pack_bytes(pack, index)` for bytes in memory (criteria 1 and 7). When the game is put together, the engine opens the pack and inserts a reader of it as the resource `AssetReader`, in place of one that the game gave. A program without `Game` makes the reader itself, with `AssetReader::of_pack_files` or `AssetReader::of_pack_bytes`.

**By the same names** (criteria 1, 2, 4 and 5). The systems of loading are not changed: they ask the reader for the file of an asset under the asset root. The reader of a pack takes the root off, brings the rest to its one spelling and finds the asset by `guid_of_name` (REQ-ASSET-012). So the root that the game named still counts, and a file that a model names is found in the same way. A name that the pack does not have is an error that names the asset and the pack, and the asset is failed with that reason. A file that a scene names by an absolute path is in the pack under that path (REQ-ASSET-012), and is found by it, also when the root of the game is a folder above the file: the reader looks for the name under the root first, and then for the whole path (issue #1370).

**States, events, marks and the budget** (criteria 3 and 6) are those of files because the same systems and threads do the work; only the reader differs. One thread at a time reads from the pack; decompressing and checking run outside that lock.

**A damaged pack** (criterion 8). The reader checks each asset when it reads it: the sizes of the chunk against those of the index, and the bytes against the hash that the chunk has for them. An asset that fails the check is failed with a reason that says that it is damaged, and the other assets of the pack are loaded. A pack whose header is not valid, or whose index is of another build or does not fit the hash in the pack, cannot be opened: this is written to the log once, and every asset fails with a reason that names the pack. No file is read in its place.

**Different from the first text of "Verification".** The existing tests of loading, states and the budget were not run a second time with a pack. New tests cover the same ground with a pack: the states and the data, the events, the marks, a budget of zero, and a model with a picture of its own. That reading is off the main thread was not tested with a pack then: the pack reader cannot be made to wait as the reader of the other tests can. Issue #474 added the test, with the reader of the pack behind a gate of the test.

Not built: a scene file is not read from this pack; a game reads its scenes from a pack of scenes, which is another pack with a setting of its own (REQ-SCENE-031). Nothing tells a game apart from the failed assets that its pack could not be opened.

Tests: `crates/vibe-engine/tests/asset_pack.rs` and `crates/vibe-assets/tests/pack_read.rs`. For an absolute path: `req_asset_013_an_absolute_name_is_found_when_the_build_is_above_the_file` and `req_asset_013_a_name_under_the_root_comes_before_an_absolute_name` in `crates/vibe-assets/tests/pack_shared_content.rs`.
