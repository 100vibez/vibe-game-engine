# REQ-RND-004: Normal maps follow the glTF convention

| Field | Value |
|---|---|
| ID | REQ-RND-004 |
| Area | Rendering |
| Priority | High |
| Status | Accepted |
| Source | Found while writing the rendering guide (`devlog/status/rendering.md`) |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

Every mesh SHALL be shaded so that a normal map with green above its middle value tilts the surface towards the top of the image, as glTF defines it.

## Rationale

The plane, sphere, cylinder, capsule and imported models tilt the surface the other way. Bumps in glTF files and in textures marked `NormalGL` are lit from the wrong side. The cube follows the convention, so the same material looks different on a cube and on a sphere.

## Acceptance criteria

1. A plane whose normal map tilts towards the top of the image is brighter when lit from that side than from the opposite side.
2. On every built-in mesh the bitangent, `cross(normal, tangent.xyz) * tangent.w`, points to the top of the texture.
3. The tangents computed for an imported model follow the same rule.

## Verification

A rendering feature test for criterion 1, a unit test over all built-in meshes for criterion 2, and a unit test on the tangent calculation of imported models for criterion 3.

## Notes

Normal maps made for the opposite convention (`NormalDX`) will look inverted. The engine has no setting to choose between the two.
