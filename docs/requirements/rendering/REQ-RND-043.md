# REQ-RND-043: A material places its textures at their size in metres on a scaled box

| Field | Value |
|---|---|
| ID | REQ-RND-043 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #660; ADR-0038 |
| Crates | `vibe-renderer`, `vibe-scene` |

## Requirement

A material SHALL be able to place its textures by the position in metres on each face of the object that it is drawn on, so that a texture repeats at the same size on every face of a scaled box, whatever the scale of each axis.

## Rationale

The levels of the demo are cubes that are scaled to floors and walls (the floor of the courtyard is 17 by 31 metres). A material read its textures at the texture coordinates of the mesh only, and those go once from 0 to 1 over each face of a cube: one picture was stretched over the whole floor, and the fetched materials of the demo could not be used. How the choice was made is in ADR-0038.

## Acceptance criteria

1. With the mapping `Box` and a scale of 1, a texture repeats once in each metre across the faces of a box, from its centre.
2. The front, a side and the top of a box whose three axes have different scales show the texture at the same size.
3. The scale of the coordinates sets the size: with 0.5, one repeat of the texture covers two metres.
4. With the mapping `Mesh`, the default, the texture is placed by the coordinates of the mesh, which the scale multiplies.
5. The textures move with the box: at the same point of a face, a box that is moved shows the same part of the texture.
6. A normal map tilts the normals of each face of a box with `Box` as it does with the coordinates of the cube, and the shadow of a masked material has the holes that its picture shows on the box.
7. The editor offers the mapping as a choice between `Mesh` and `Box`, and the material of a new component has `Mesh` and a scale of 1 and 1.
8. A material without these fields is drawn as before.

## Verification

Tests of pictures in `crates/vibe-engine/tests/render_features/texture_mapping.rs`, named `req_rnd_043_*`, with a picture red on its left half and blue on its right half, a picture that tilts normals, and a panel with holes.

| Criterion | How |
|---|---|
| 1, 2 | `req_rnd_043_a_box_shows_its_textures_once_in_each_metre_of_each_face`: a box of 4 by 2 by 3 metres, red and blue in turns in each half metre of its front, right side and top |
| 3 | `req_rnd_043_the_scale_of_the_coordinates_sets_the_size_in_metres` |
| 4 | `req_rnd_043_the_coordinates_of_the_mesh_repeat_by_the_scale` |
| 5 | `req_rnd_043_the_textures_move_with_the_box` |
| 6 | `req_rnd_043_a_normal_map_tilts_the_same_way_on_each_face` and `req_rnd_043_a_shadow_has_the_holes_that_the_box_shows` |
| 7 | `req_rnd_043_the_editor_offers_the_texture_mapping_as_a_choice` in `crates/vibe-scene/src/registry/described.rs` |
| 8 | `req_rnd_043_the_row_has_the_texture_mapping_of_the_material` in `crates/vibe-renderer/src/pbr/uniforms.rs`: a default material gives the row the coordinates of the mesh, once. The other tests of pictures in `render_features`, whose materials do not have the fields, pass unchanged |

## Notes

`Box` is meant for meshes with flat faces. A face is placed by the normals of its corners, so on a round mesh a face whose corners point different ways shows the texture stretched. Triplanar mapping, for round meshes, is not part of this requirement (ADR-0038, "Not decided here").
