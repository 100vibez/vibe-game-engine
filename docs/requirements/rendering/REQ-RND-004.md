# REQ-RND-004: Normal maps follow the glTF convention

| Field | Value |
|---|---|
| ID | REQ-RND-004 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Found while writing the rendering guide (`devlog/status/rendering.md`) |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

Every mesh SHALL be shaded so that a normal map with green above its middle value tilts the surface towards the top of the image, as glTF defines it.

## Rationale

Before this was implemented, the plane, sphere, cylinder, capsule and imported models tilted the surface the other way. Bumps in glTF files and in textures marked `NormalGL` were lit from the wrong side. The cube already followed the convention, so the same material looked different on a cube and on a sphere.

## Acceptance criteria

1. A plane whose normal map tilts towards the top of the image is brighter when lit from that side than from the opposite side.
2. On every built-in mesh the bitangent, `cross(normal, tangent.xyz) * tangent.w`, points to the top of the texture.
3. The tangents computed for an imported model follow the same rule.

## Verification

| Criterion | Test |
|---|---|
| 1 | `normal_maps_follow_the_gltf_convention` in `crates/vibe-engine/tests/render_features/materials.rs` |
| 2 | `tangents_match_the_texture_coordinates` in `crates/vibe-renderer/src/mesh_shapes.rs` |
| 3 | `imported_tangents_follow_the_gltf_convention` in `crates/vibe-engine/src/render/mesh_cache.rs` |

## Notes

Normal maps made for the opposite convention (`NormalDX`) will look inverted. The import settings beside the file can say that its green points down (REQ-RND-038).
