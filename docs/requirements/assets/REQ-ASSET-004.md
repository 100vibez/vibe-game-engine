# REQ-ASSET-004: A file is read once, whatever uses it

| Field | Value |
|---|---|
| ID | REQ-ASSET-004 |
| Area | Assets |
| Priority | High |
| Status | Proposed |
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

### As built so far (issue #365)

The part of criterion 1 in `vibe-assets` is built. `AssetReader` is the value that reads the bytes of a file. Its default reads from the disk. `GltfLoader::load_with` reads a model and its buffers through it, and `GltfTexture::encoded_with` reads a picture of a model through it. The tests are in `crates/vibe-assets/tests/asset_reader.rs`.

The engine does not use the reader yet. Criteria 2 to 6 are open, so the status stays `Proposed`.
