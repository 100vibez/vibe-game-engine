# REQ-RND-009: Models are drawn with the materials of their file

| Field | Value |
|---|---|
| ID | REQ-RND-009 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Finding #54, `devlog/research/engine-review-2026-12-02.md`; *Missing* list in `devlog/status/rendering.md` |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

An entity that has a model file as its mesh and no `Material` of its own SHALL be drawn with the materials that the file assigns to its parts.

## Rationale

A model file usually has several parts with different materials, such as the paint, glass and tyres of a car. Before this was implemented, the engine merged all parts into one mesh and drew it with the entity's `Material`, so the whole model had one colour. An entity without a `Material` was not drawn at all.

## Acceptance criteria

1. In a model with two parts and two materials, each part shows its own base colour.
2. Metallic, roughness and emissive values of the file are used as they are.
3. A part without a material uses the default material of glTF: white, metallic 1, roughness 1.
4. An entity with a `Material` is drawn with that material on all parts, as before.
5. A model that is placed several times, with and without a `Material`, shows the right material on each entity.
6. An entity with a primitive mesh and no `Material` is still not drawn.

## Verification

| Criterion | Test |
|---|---|
| 1, 4, 5 | `models_show_the_materials_of_their_file` in `crates/vibe-engine/tests/render_features/models.rs` |
| 2 | `values_of_a_file_are_used_as_they_are` in `crates/vibe-engine/src/render/model/tests.rs`, and `textures_of_a_file_look_like_textures_of_a_material` in `render_features/models.rs` |
| 3 | `a_part_without_a_material_uses_the_default_of_gltf` in `crates/vibe-engine/src/render/model/tests.rs` |
| 6 | `only_models_can_be_drawn_without_a_material` in `crates/vibe-engine/src/render/extraction/tests.rs` |

## Notes

How a scene chooses between the two materials is decided in `docs/decisions/ADR-0003-model-materials.md`.

Textures are covered by REQ-RND-010, transparency by REQ-RND-011 and double-sided surfaces by REQ-RND-012.

Not covered: changing the material of a single part, vertex colours, and material extensions of glTF such as sheen. The emissive strength of a file is covered by REQ-RND-059, transmission by REQ-RND-081, the clear coat by REQ-RND-152 and light through thin surfaces by REQ-RND-154.
