# REQ-ASSET-005: A system can ask whether an asset is loading, loaded or failed

| Field | Value |
|---|---|
| ID | REQ-ASSET-005 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #346; decision 10 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

A system SHALL be able to read, for a handle, whether its asset is loading, loaded or failed.

## Rationale

Only the renderer knows what is loaded, and it tells no one. A game cannot show a loading screen, and cannot tell a model that is late from one that is missing.

The rationale describes the code before issue #383.

## Acceptance criteria

1. A resource of the world answers for a handle with one of: loading, loaded, failed.
2. The answer for a handle that an entity got in this frame (REQ-ASSET-003) is never "unknown": it is loading, loaded or failed.
3. The state failed holds the reason as text.
4. When the state is loaded, the same resource gives the data of the asset. When it is not, it gives none.
5. A system can get the handle of a name without an entity, and ask with it.
6. The loading that changes the states is a system in a phase of the frame. The system of the phase `Draw` reads no file.

## Verification

Tests named `req_asset_005_*` in `vibe-engine`, with a `vibe_core::App`, no window and a reader that is given by the test (REQ-ASSET-004). They read the state before and after frames, for a file that is good and for one that is missing. Criterion 6 is an inspection.

## Notes

"Loaded" says that the data is in the store. The copy on the GPU is made by the renderer when it first needs it.

Until REQ-ASSET-009 is done, the loading system waits for the file, so a game sees "loading" only for a short time.

### As built (issue #383)

The stores are three resources of the type `Assets<T>` of `vibe-assets`: `Assets<GltfScene>` for models, `Assets<EncodedImage>` for the pictures of materials and `Assets<HdrImage>` for sky pictures. `load_state` answers for a handle, and `get` gives the data while the state is `Loaded`. `AssetPlugin` adds them.

- **A model** is kept as its file describes it: meshes, materials, and the pictures that are inside the file.
- **A picture of a material** is kept as `EncodedImage`: the bytes of its file and its size, which is read from the head of the file. The pixels are not decoded into the store. The renderer makes a compressed texture from the bytes, and finds one that it made in an earlier run by the bytes, without decoding. Decoded pixels in the store would need about four bytes for each pixel for as long as the asset lives, and would decode every picture at every start.
- **A sky picture** is kept decoded, as `HdrImage`.

`LoadState` has a fourth value, `NotLoaded`. It is the answer for a handle that no entity has named yet (criterion 5). The loading system sets every handle of a handle component to another state in the frame in which the component is written (criterion 2).

The loading system is `load_assets` in `crates/vibe-engine/src/asset_loading.rs`. It runs in the phase `Derive`, after the systems that write the handle components. The pictures that the materials of a model file name by path are loaded with the model, as assets of their own.

The renderer makes its copies from the stores (`Stores` in the same file). It no longer has the reader. An entity can name an asset after the loading system of its frame ran, for example from a system in `Collect`: the renderer then draws the entity without the asset, and makes its table of objects again in each frame until the asset is loaded or failed.

`HeadlessRenderer` has a world without systems. It calls the same loading code before it draws a frame, for the assets that its copy step found new.

**Criterion 6 is open in one part**, so the status is `Implemented`. The system of the phase `Draw` reads no file of an asset. It still reads and writes the folder of compressed textures (`TextureSettings::folder`) when it makes a texture, as before. That work moves out of the frame with REQ-ASSET-009.

Tests: `req_asset_005_*` in `crates/vibe-engine/tests/asset_loading.rs`, in `crates/vibe-assets/src/storage.rs` and in `crates/vibe-engine/src/render/state/scene_objects/tests.rs`.

### As built (issue #388)

The loading system no longer waits for the file (REQ-ASSET-009). An asset is in the state `Loading` from the frame in which an entity names it until a later frame. The open part of criterion 6 stays open: it is the second part of line 5 of ADR-0013.

### As built (issue #391)

Criterion 6 is met in full, so the status is `Verified`. Threads make the textures of a picture now, and they read and write the folder of compressed textures. The system of the phase `Draw` reads no file and writes none.

The renderer makes its table of objects again when an asset or a copy that the table waits for is there, and no longer in each frame while an entity waits.
