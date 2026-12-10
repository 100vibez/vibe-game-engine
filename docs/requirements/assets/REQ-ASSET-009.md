# REQ-ASSET-009: Loading an asset does not make a frame longer than a stated budget

| Field | Value |
|---|---|
| ID | REQ-ASSET-009 |
| Area | Assets |
| Priority | High |
| Status | Verified |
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

### As built (issue #391)

This closes what issue #388 left open.

**The copies of the renderer.** When an asset is loaded, the renderer asks threads of its own for its copies: the textures of a picture (decoding, mipmaps, compression, and the folder of compressed textures), and the meshes of a model. The threads are of the standard library, one for each processor core but one and eight at most, and they start when the first copy is asked for. The frame takes finished copies and sends them to the GPU. Until a copy is there, the entity is drawn as while the asset loads. A model without a `Material` appears when its meshes and all the textures of its file are made; these textures are asked for when the meshes are there.

**One budget for a frame.** The loading system notes the time that it used. The renderer has what is left of `AssetBudget` to take copies, and takes at least one. So a frame can be longer than the budget by one asset and one copy.

**The table of objects** is made again when an asset or a copy that it waits for is there, and no longer in every frame.

**`AssetQueue::copying`** counts the copies that the renderer is still making. The marks follow the stores, so an entity can be without the waiting mark some frames before its asset is in the picture. A game that waits for the picture reads this count too.

**`HeadlessRenderer`** waits for every copy before it draws. `scripts/same_pictures.sh` finds its 29 pictures equal to those of `develop`, byte for byte, with the reference scene among them.

**The picture of the sky** is not changed: its file is decoded by the loading threads, and the renderer sends it to the GPU and draws the maps of the sky in one frame.

#### The measurement

By hand, on 2026-12-11: Intel Sponza (72 pictures, 1678 MB of textures on the GPU, 308 objects), 1920x1080 without a window, the default configuration, a release build, an Intel Core i7-9700K with 8 cores and a GeForce RTX 2080 SUPER. An app without a window ran its systems, and the renderer drew each frame to a texture. The model was spawned after 180 frames. "CPU" is the time of the main thread for one frame; "with the GPU" also waits until the GPU has finished the frame.

| | Before (`develop`, `aa2b572`) | After, 60 frames in a second |
|---|---|---|
| Compressed textures are kept from an earlier run | One frame of 1.8 to 2.0 s (3 runs) | About 190 frames. Longest frame 17 to 22 ms CPU, 26 to 31 ms with the GPU. No frame over 33.3 ms (5 runs) |
| Nothing is kept: every picture is compressed | One frame of 34.5 s (1 run) | 38 s, 1977 frames. Longest frame 85 ms CPU; 25 frames over 16.7 ms. With the GPU: longest 577 ms, 12 frames over 100 ms (1 run) |

- **What is still long.** Sending one texture of 4096x4096 to the GPU takes 6 to 14 ms on the main thread. It is one copy, so the budget cannot split it. While pictures are compressed, the default encoder uses the GPU, and the frames share the GPU with it: that is where the frames of the second row come from. Both are left as they are.
- **The default of the budget stays 2 milliseconds.** A small copy takes less than 0.1 ms and a large one more than any budget that fits into a frame, so the number decides only how many small copies a frame takes together. With 2 ms the longest frame was the budget and one large copy.
- **The row without kept textures** was measured once, before the last change of the code, which made the table of objects once for `HeadlessRenderer` and kept the bind groups of waiting materials. The row with kept textures was measured again after it.
- **Three runs that are not explained.** Without a limit on the frame rate, 28 of 31 runs with kept textures loaded the scene in 2.3 to 4.6 s with a longest frame of 14 to 28 ms. Three runs took 30 to 60 s: each frame that took a copy needed 0.4 to 0.8 s, and the frames after loading were eight times slower than in the other runs as well. The cause was not found. Other programs used the processor and the GPU of the machine at the time, and the last 20 runs in a row were all fast.

The program that measured is not in the repository.

Tests: `crates/vibe-engine/src/render/copies.rs`, `crates/vibe-engine/src/render/state/scene_objects/tests.rs`, and `shared_data_is_not_copied_and_keeps_its_value` in `crates/vibe-assets/src/storage.rs`.
