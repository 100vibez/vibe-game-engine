# REQ-ASSET-009: Loading an asset does not make a frame longer than a stated budget

| Field | Value |
|---|---|
| ID | REQ-ASSET-009 |
| Area | Assets |
| Priority | High |
| Status | Implemented |
| Source | Issue #346; decision 8 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

The engine SHALL read and decode assets off the main thread, and SHALL take finished assets into the world within a budget of time for each frame.

## Rationale

A file is read, decoded, compressed and uploaded before the system of the phase `Draw` returns, so the frame waits. A cell of a large world cannot appear without a stop if each of its models stops the frame (ADR-0011, step 3).

## Acceptance criteria

1. While the reader of an asset has not returned, frames go on, and the state of the asset is loading.
2. After the reader returned, the asset becomes loaded within a number of frames that depends only on the budget and on the assets that finished before it.
3. The budget is a setting that a game can change. Its default is stated in the documentation of the setting.
4. In one frame the engine takes finished assets until the budget is used. It takes at least one, so that loading always moves on.
5. With a budget of zero and five finished assets, one asset becomes loaded in each of the next five frames.
6. Assets become loaded at one point of the frame. A system never sees an asset change its state between two of its own reads in one frame.
7. A game that needs an asset before it goes on can wait with the state (REQ-ASSET-005) or the marks (REQ-ASSET-007). The engine has no setting that makes a frame wait.

## Verification

Tests named `req_asset_009_*` in `vibe-engine`, with a reader that blocks until the test lets it go. They count frames and read states. The time of a frame while a large model loads is measured once, by hand, with the reference scene of issue #92, and the number is written in the pull request.

## Notes

The default of the budget is chosen from that measurement. Until then the requirement does not state a number.

What counts against the budget is the work on the main thread: putting data into the store, and what the renderer uploads for it.

Which threads do the work is chosen in the pull request, together with the loading of cells of ADR-0011.

### As built (issue #388)

The loading system gives the file of each new asset to threads of the engine's own: one for each processor core but one, and four at most. They are threads of the standard library, started when the first asset is asked for. A thread reads the file through the `AssetReader` and decodes it. The resource `AssetQueue` holds what the threads have finished, and gives two counts to a game: the files that are still read, and the assets that wait to be taken.

The loading system takes finished assets into the stores in the phase `Derive`. This is the one point of a frame at which an asset becomes loaded or failed (criterion 6). The budget is the resource `AssetBudget`, with a default of 2 milliseconds. Putting an asset into its store takes far less than that, so the default takes every asset that is finished; the number is not chosen from a measurement yet.

A model that is read asks for the pictures that its file names by path, and becomes loaded when they are loaded or failed. So the marks of REQ-ASSET-007 now wait for those pictures too.

`HeadlessRenderer` loads before it draws, as before. Its pictures and its measurements do not change.

**Open**, so the status is `Implemented`:

- The copies of the renderer. In the frame in which an asset becomes loaded, the system of the phase `Draw` still makes the texture of a picture (mipmaps and compression) and the buffers of a mesh. A large model still makes that frame long. This is the second part of line 5 of ADR-0013 and has its own issue.
- The measurement by hand that "Verification" asks for, and the default of the budget that is chosen from it. They belong to that second part: the notes above say that the uploads of the renderer count against the budget.
- While an entity waits for an asset, the renderer makes its table of objects again in every frame.

Criteria 6 and 7 are inspections: one system changes the states, and the engine has no setting that waits.

Tests: `crates/vibe-engine/tests/asset_budget.rs`.
