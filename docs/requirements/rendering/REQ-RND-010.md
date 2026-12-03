# REQ-RND-010: Models are drawn with the textures of their file

| Field | Value |
|---|---|
| ID | REQ-RND-010 |
| Area | Rendering |
| Priority | High |
| Status | Proposed |
| Source | Finding #54, `devlog/research/engine-review-2026-12-02.md`; *Missing* list in `devlog/status/rendering.md` |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

When a model is drawn with the materials of its file, the textures of those materials SHALL be applied in the same way as the textures of a `Material`.

## Rationale

Most models get their look from textures. The loader keeps only the base colour texture of a material, and drops images that are separate files next to the model (`parse_texture` in `crates/vibe-assets/src/gltf_loader.rs`). A dropped image also shifts the positions of the ones after it, so an index can point at the wrong texture. The renderer uses none of them.

## Acceptance criteria

1. The base colour, metallic-roughness, normal, occlusion and emissive textures of a file are each visible in the picture.
2. Images work in all three forms that glTF allows: inside a `.glb` file, as a data URI, and as a separate file next to the model.
3. Colour textures are decoded as sRGB and the others as linear data, also when one image is used for both.
4. The normal scale and the occlusion strength of the file are used.
5. An image that cannot be loaded is reported once in the log. The model is still drawn, as if that texture were not there, and the other textures stay in their places.
6. A texture that uses a second set of texture coordinates is not applied, and is reported once in the log.

## Verification

Rendering feature tests with model files that the tests write themselves, for criteria 1, 2 and 5. Unit tests on the loader for criteria 2 and 4 to 6, and a unit test or rendering test for criterion 3.

## Notes

Depends on REQ-RND-009. REQ-RND-004 (normal maps) and REQ-RND-005 (mipmaps) apply to these textures too.

Not covered: a second set of texture coordinates, texture transforms (`KHR_texture_transform`), compressed textures (KTX2) and the sampler settings of the file. Textures always repeat, as they do for a `Material`.
