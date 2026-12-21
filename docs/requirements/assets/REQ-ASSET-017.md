# REQ-ASSET-017: A model in memory has a type that is not named after a file format

| Field | Value |
|---|---|
| ID | REQ-ASSET-017 |
| Area | Assets |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #468; decision 3 of `docs/decisions/ADR-0017-file-formats.md`; `devlog/research/study-file-formats.md` |
| Crates | `vibe-assets`, `vibe-engine`, `vibe-renderer`, `vibe-editor` |

## Requirement

The engine SHALL hold a loaded model in a type of its own, whose name and fields do not come from one file format, and the reader of a file format SHALL be the only code that names that format.

## Rationale

A loaded model is a `GltfScene`, with `GltfNode`, `GltfMesh`, `GltfMaterial` and `GltfTexture` (`crates/vibe-assets/src/gltf_loader/`). 28 source files name it, and so does the public API: a game reads the model of an entity as a `Handle<GltfScene>`. A model from another format would either be given a wrong name or need a second type that every user learns. The form of a model in a pack (REQ-ASSET-018) also needs a type that belongs to the engine.

## Acceptance criteria

1. No public item of `vibe-assets` or `vibe-engine` outside the reader of glTF has the name of a file format in its name.
2. The type holds what the engine uses of a model today: the nodes with their hierarchy and transforms, the meshes with their parts and vertex data, the materials, and the pictures that the materials show, by name or as bytes inside the model.
3. The reader of glTF gives this type. Nothing outside the reader depends on the `gltf` crate.
4. A scene with a model gives the same picture as before. The reference pictures of the renderer do not change.
5. A game that names a model by its path needs no change other than the names of the types.

## Verification

An inspection of the public items for criterion 1 and of the manifests for criterion 3. The tests of loading and of the renderer that exist pass with the new names. The pictures are compared with `scripts/same_pictures.sh`.

## Notes

The names of the types are choices for the maintainer, listed in the pull request.

This changes files of the rendering area. It starts when no open pull request of the rendering work changes the same files, and is agreed with that work first.

The fields of the type are those that the engine uses today. What another format has and the type has no place for is the subject of the reader of that format.
