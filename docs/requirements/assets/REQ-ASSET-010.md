# REQ-ASSET-010: An asset that nothing uses is removed after a stated wait

| Field | Value |
|---|---|
| ID | REQ-ASSET-010 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #346; decisions 11 and 12 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

The engine SHALL remove the data of an asset that nothing has used for a stated wait.

## Rationale

No map of the renderer loses an entry while the program runs. A game that changes scenes grows until it stops. REQ-SCENE-025 lets a running game remove a scene, and removing it should give memory back.

## Acceptance criteria

1. A use of an asset is a component that names it, on an entity that exists, or a hold of REQ-ASSET-011.
2. When an asset has had no use for the whole wait, its data leaves the store and the renderer frees its copy. A game that takes an asset out of its store itself, or puts other data there: REQ-ASSET-030.
3. When an asset is used again before the wait is over, it is kept and its file is not read again.
4. When an asset is used again after it was removed, it is read again and becomes loaded again.
5. The wait is a setting that a game can change. Its default is stated in the documentation of the setting. A wait of zero removes in the frame in which the last use ended.
6. All removals of a frame happen at one point of the frame.
7. Despawning an entity ends its uses, in the same way as removing the component.
8. A handle that a game kept after the asset was removed answers that the asset is not loaded. It does not answer for another asset.

## Verification

Tests named `req_asset_010_*` in `vibe-engine`, with a reader that counts, a clock that the test sets, and the count of entries in the store. That the renderer frees its copy is tested on the maps of the renderer where a test can reach them, and inspected otherwise.

## Notes

The wait avoids reading again what a change of scene removes and adds.

A handle does not count its copies (decision 11). So a handle in a component of a game, with no name beside it, does not keep an asset. A game that wants that uses REQ-ASSET-011.

### As built (issue #406)

**Uses.** The system that notes a changed handle component (`MeshAssets`, `MaterialAssets`, `SkyboxAssets`) also counts: it remembers what each component of each entity names, and adds and takes away one use for each name. A name that is in two places of one component is two uses. Despawning an entity removes its components, so its uses end in the same way (criterion 7). A model is a use of each picture that its file names as a file of its own, from the frame in which the model is read until the model is removed. So such a picture stays while the model is used, though no component names it.

**Removal.** One system removes, at the end of the systems of the assets in the phase `Derive` (criterion 6). It removes each asset that has no use and whose last use ended at least the wait ago, by `Time`. The data and the state leave the store, so the state of the handle is `NotLoaded` again. The table of names keeps the name and its handle, so a handle never answers for another asset (criterion 8), and an asset that is used again gets the handle that it had. A model that is removed ends its uses of its pictures as of the time at which its own last use ended, so a picture that only the model used goes in the same frame.

The wait is the resource `AssetRemovalWait`, with a default of 5 seconds. No measurement chose the number: what the wait has to cover is the time between the removal of one scene and the entities of the next, and the engine does not load scenes that way yet (ADR-0011, step 3). With a wait of zero an asset is removed in the frame in which its last use ended, in the phase `Derive`, before that frame is drawn. Criterion 5 said "at the end of the frame" and was changed to say this.

**Two cases that the criteria do not name.**

- An asset whose last use ends while its file is read stays in the state loading until it is loaded. It is removed then, when its wait is over.
- An asset that failed has no data. It keeps its state and is not read again, as REQ-ASSET-008 asks.

**The renderer.** It frees its copies in the first frame that it draws after a removal: the meshes of a model, the textures of a picture, and the bind groups of materials that show them. It looks at its copies only when a store has noted that data left it or was replaced (REQ-ASSET-030); until issue #1286 the engine counted its own removals, and a removal by a game was not seen. A copy that a thread was still making when the asset was removed is dropped by the frame that takes it. The memory of the GPU is given back by the graphics library when nothing holds a texture or a buffer any more; that the driver has less memory in use afterwards was not measured.

The world of `HeadlessRenderer` has no systems, so nothing is removed there.

Tests: `crates/vibe-engine/tests/asset_removal.rs` for the stores, with a reader that counts and a clock that stands still but for the frames that the test gives a length. `crates/vibe-engine/src/render/state/scene_objects/freeing/tests.rs` for the copies of the renderer. The system that draws into a window gets the removals in the same way as the tests, but no test runs it.
