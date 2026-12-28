# REQ-RND-010: Models are drawn with the textures of their file

| Field | Value |
|---|---|
| ID | REQ-RND-010 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Finding #54, `devlog/research/engine-review-2026-12-02.md`; *Missing* list in `devlog/status/rendering.md` |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

When a model is drawn with the materials of its file, the textures of those materials SHALL be applied in the same way as the textures of a `Material`.

## Rationale

Most models get their look from textures. Before this was implemented, the loader kept only the base colour texture of a material, and dropped images that are separate files next to the model. A dropped image also shifted the positions of the ones after it, so an index could point at the wrong texture. The renderer used none of them.

## Acceptance criteria

1. The base colour, metallic-roughness, normal, occlusion and emissive textures of a file are each visible in the picture.
2. Images work in all three forms that glTF allows: inside a `.glb` file, as a data URI, and as a separate file next to the model.
3. Colour textures are decoded as sRGB and the others as linear data, also when one image is used for both.
4. The normal scale and the occlusion strength of the file are used.
5. An image that cannot be loaded is reported once in the log. The model is still drawn, as if that texture were not there, and the other textures stay in their places.
6. A texture that uses a set of texture coordinates after the second is not applied, and is reported once in the log. The first two sets are read (REQ-ASSET-044).

## Verification

Tests in `models.rs` are in `crates/vibe-engine/tests/render_features/`, tests of the loader in `crates/vibe-assets/src/gltf_loader/tests.rs`.

| Criterion | Test |
|---|---|
| 1 | `textures_of_a_file_look_like_textures_of_a_material` in `models.rs` |
| 2 | `images_can_be_inside_or_next_to_a_model` in `models.rs` |
| 3 | `one_image_can_hold_colours_and_data` in `models.rs` |
| 4 | `all_textures_and_strengths_of_a_material_are_read` in the loader, and the test of criterion 1 |
| 5 | `a_missing_image_does_not_affect_the_others` in `models.rs`, and `an_unreadable_image_keeps_the_places_of_the_others` in the loader |
| 6 | `req_asset_044_a_texture_on_a_third_set_of_coordinates_is_left_out` in `crates/vibe-assets/src/gltf_loader/tests/placement.rs` |

That criteria 5 and 6 report a problem once was checked by inspection: a model and its images are loaded once and then kept, also when loading fails.

## Notes

Depends on REQ-RND-009. REQ-RND-004 (normal maps) and REQ-RND-005 (mipmaps) apply to these textures too.

Not covered: compressed textures (KTX2) and the sampler settings of the file. Where a texture lies on the mesh, by its set of texture coordinates and its transform (`KHR_texture_transform`), is REQ-ASSET-044. Textures repeat, as they do for a `Material`, unless the settings beside the picture or the model say otherwise (REQ-RND-041).
