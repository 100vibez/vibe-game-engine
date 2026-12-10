# REQ-ASSET-004: A file is read once, whatever uses it

| Field | Value |
|---|---|
| ID | REQ-ASSET-004 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #346; decision 6 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

The engine SHALL read and decode the file of an asset once, however many entities and components use it.

## Rationale

A model that one entity uses with a `Material` and another without one is read and uploaded twice, into two maps of the renderer. A picture that a model file and a `Material` both name is uploaded twice.

## Acceptance criteria

1. The engine reads the bytes of an asset through a value that the caller can replace. The default reads a file. A test gives one that counts.
2. Any number of entities that name one model cause one read of its file.
3. A model that is used by one entity with a `Material` and by another without one is read once, and its mesh data is stored once.
4. A picture that a model file names by path and that a `Material` also names is read and decoded once.
5. The renderer finds its copy of an asset by the handle, not by text.
6. The picture that is drawn for a model with a `Material` and for one without is the same as before this requirement.

## Verification

Tests named `req_asset_004_*` in `vibe-engine`, with a reader that counts the reads of each name. Criterion 5 is an inspection of the maps of the renderer. Criterion 6 is the screenshot tests of the renderer that exist, and a look at an example with a model.

## Notes

The renderer may keep more than one copy of a picture on the GPU when two uses need different forms, for example colour and plain numbers. This requirement is about reading and decoding.

A picture that is stored inside a model file has no name of its own and belongs to the model.

### As built (issues #365 and #369)

`AssetReader` of `vibe-assets` is the value that reads the bytes of a file. Its default reads the disk. The engine takes it from the resources of the world and reads models, the buffers and pictures of models, the textures of materials and the picture of the sky through it.

The copies that the renderer gets hold the handle of each asset next to its file. The handle is the one that the table `AssetNames` gives for the text, so it is equal to the one in the handle components of REQ-ASSET-003. The renderer does not read those components: its copy step asks the table itself, so it also works in a world that has no systems, as the one of `HeadlessRenderer`.

The maps of the renderer have the handle as their key: the models, the textures, the bind groups of materials and the picture of the sky. A picture inside a model is known by the handle of the model and the index of the image.

A model is one entry. Its meshes are made once, one for each material that the file uses. An entity with a `Material` draws these meshes with its material, where before it drew one mesh of the whole model. The pictures of the file are made when the first entity without a `Material` draws the model; until then the engine keeps their encoded bytes.

Tests: `crates/vibe-assets/tests/asset_reader.rs`, `crates/vibe-engine/tests/render_features/read_once.rs` and `req_asset_004_the_copies_hold_the_handles_of_the_table` in `crates/vibe-engine/src/render/asset_paths.rs`. Criterion 6: the tests of `crates/vibe-engine/tests/render_features/models.rs` pass unchanged.

### As built (issue #383)

Loading is a system now (REQ-ASSET-005), and it has the table of names. A picture that a model file names by path gets the handle of its own name, and is read once into the store of pictures. A `Material` that names the same file gets the same handle, so the file is read once and the texture on the GPU is made once. This closes criterion 4: `req_asset_004_a_picture_of_a_model_and_of_a_material_is_read_once`.

"Decoded once" of criterion 4 holds for the texture on the GPU. The store keeps the content of the file, not its pixels (see REQ-ASSET-005, "As built").

Two sentences above are no longer true. The renderer reads no file: it makes its copies from the stores. And the pictures that a model file names by path are read with the model, also when no entity shows them yet; the textures on the GPU are still made when the first entity without a `Material` draws the model.
