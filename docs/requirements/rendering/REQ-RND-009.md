# REQ-RND-009: Models are drawn with the materials of their file

| Field | Value |
|---|---|
| ID | REQ-RND-009 |
| Area | Rendering |
| Priority | High |
| Status | Accepted |
| Source | Finding #54, `devlog/research/engine-review-2026-12-02.md`; *Missing* list in `devlog/status/rendering.md` |
| Crates | `vibe-assets`, `vibe-engine` |

## Requirement

An entity that has a model file as its mesh and no `Material` of its own SHALL be drawn with the materials that the file assigns to its parts.

## Rationale

A model file usually has several parts with different materials, such as the paint, glass and tyres of a car. The engine merges all parts into one mesh (`merge_scene` in `crates/vibe-engine/src/render/mesh_cache.rs`) and draws it with the entity's `Material`, so the whole model has one colour. An entity without a `Material` is not drawn at all (`collect_renderable_entities` in `crates/vibe-engine/src/render/extraction.rs`). The loader reads only the base colour, metallic and roughness of a material, and nothing in the renderer uses them.

## Acceptance criteria

1. In a model with two parts and two materials, each part shows its own base colour.
2. Metallic, roughness and emissive values of the file are used as they are.
3. A part without a material uses the default material of glTF: white, metallic 1, roughness 1.
4. An entity with a `Material` is drawn with that material on all parts, as before.
5. A model that is placed several times, with and without a `Material`, shows the right material on each entity.
6. An entity with a primitive mesh and no `Material` is still not drawn.

## Verification

Rendering feature tests with small model files that the tests write themselves, as `imported_gltf_mesh_is_drawn` does, for criteria 1, 4, 5 and 6. Unit tests on the loader and on the conversion to engine materials for criteria 2 and 3.

## Notes

How a scene chooses between the two materials is decided in `docs/decisions/ADR-0003-model-materials.md`.

Textures are covered by REQ-RND-010, transparency by REQ-RND-011 and double-sided surfaces by REQ-RND-012.

Not covered: changing the material of a single part, vertex colours, and material extensions of glTF such as clear coat or emissive strength.
