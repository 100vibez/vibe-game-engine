# REQ-ASSET-044: The textures of a model lie where its file puts them

| Field | Value |
|---|---|
| ID | REQ-ASSET-044 |
| Area | Assets |
| Priority | High |
| Status | Implemented |
| Source | Issue #1661 |
| Crates | `vibe-assets`, `vibe-renderer`, `vibe-engine` |

## Requirement

A texture of a material of a model SHALL be read at the texture coordinates that the file names for it, with the transform that the file gives it.

## Rationale

A file of glTF says for each texture of a material which set of texture coordinates of the mesh it uses, and with `KHR_texture_transform` how the coordinates are scaled, turned and moved first. Modelling programs write both often: a small picture of a surface is repeated 30 times over a body, and the occlusion map of the whole body lies on a second set of coordinates.

Before this was implemented the reader took the first set of coordinates only and no transform. A picture that the file repeats was stretched once over the whole part, and a texture on the second set was left out with a warning (REQ-RND-010, criterion 6, as it was). A model looked right only after a tool outside the engine had written the transforms into its coordinates.

## Acceptance criteria

1. For each texture of a material (base colour, metallic-roughness, normal, occlusion, emissive, transmission, clear coat) the reader keeps the set of texture coordinates, 0 or 1, and the offset, the rotation and the scale of `KHR_texture_transform`. A set of coordinates in the transform replaces that of the texture. A file that requires the extension loads.
2. A texture is read at the coordinate of the mesh scaled, then turned, then moved: `u' = cos(r)·sx·u + sin(r)·sy·v + ox` and `v' = cos(r)·sy·v - sin(r)·sx·u + oy`, for the scale `s`, the rotation `r` and the offset `o`. A texture without a transform is read at the coordinate itself.
3. The reader keeps the second set of texture coordinates of a part of a mesh (`TEXCOORD_1`) if a texture of the material of the part lies on it. A set that no applied texture reads takes no memory.
4. The mesh of a material carries up to two texture coordinates for each vertex. The first is that of the base colour texture, or of the first texture in the order of criterion 1 if the base colour has none. The second is that of the first texture that lies otherwise; a texture that criterion 5 leaves out for its partner takes no coordinate. Every map is read at its own of the two, in every pass that reads it, and the tangents follow the coordinate of the normal map. A mesh whose textures all lie alike carries one coordinate and no memory for a second. A vertex for which the file has no coordinate in a set has zero.
5. A texture that lies in a third way is not applied, and the reader of the file names its slot and its material in the log. A transmission map is in one picture with the emissive map (ADR-0154): if it lies otherwise than the emissive map it is not applied, and the reader says so in the log. The picture of a clear coat is in one picture with the occlusion map in the same way (ADR-0223, REQ-RND-152).
6. A texture on a third or later set of texture coordinates is not applied, and the reader of the file names its slot and its material in the log.
7. The roughness of a material takes the spread of its normal map (ADR-0098) only if both maps lie alike.
8. The form of a model in a pack (REQ-ASSET-018) carries the second coordinates of the parts and the placement of each texture. The build step does not report `KHR_texture_transform` or `TEXCOORD_1` as left out.

## Verification

Every test makes its model itself. Tests of the reader are in `crates/vibe-assets/src/gltf_loader/tests/placement.rs`, those of the form in `crates/vibe-assets/src/model/tests.rs` and `crates/vibe-assets/tests/model_pack.rs`. Tests of the mesh are in `crates/vibe-engine/src/render/mesh_cache.rs`, of the material in `crates/vibe-engine/src/render/model/tests.rs`. The tests in `crates/vibe-engine/src/render/state/scene_objects/second_coordinates_tests.rs` draw a square on the GPU and read the picture.

| Criterion | Test |
|---|---|
| 1 | `req_asset_044_the_transform_and_the_coordinates_of_each_texture_are_read` |
| 2 | `req_asset_044_a_coordinate_is_scaled_then_turned_then_moved`, `req_asset_044_the_mesh_of_a_material_has_the_coordinates_of_its_textures`, and on the GPU `req_asset_044_a_map_is_read_where_its_transform_puts_it` |
| 3 | `req_asset_044_the_second_coordinates_of_a_mesh_are_read` |
| 4 | `req_asset_044_a_mesh_carries_two_coordinates_for_the_textures_of_its_material`, `req_asset_044_the_mesh_of_a_material_has_the_coordinates_of_its_textures`, `req_asset_044_tangents_follow_the_coordinates_of_the_normal_map`, `req_asset_044_every_vertex_has_its_coordinates_when_a_set_is_short_or_long`, and on the GPU `req_asset_044_a_map_on_the_second_coordinates_is_read_there` for a solid and a blended surface |
| 5 | `req_asset_044_a_texture_that_lies_in_a_third_way_is_left_out` and `req_asset_044_a_texture_that_lies_in_a_third_way_is_not_in_the_material`, and `req_rnd_152_the_picture_of_a_coat_lies_as_the_occlusion_does` for a clear coat |
| 6 | `req_asset_044_a_texture_on_a_third_set_of_coordinates_is_left_out`, and `req_rnd_081_zero_factor_and_unavailable_map` for a transmission map |
| 7 | `req_asset_044_the_roughness_takes_the_spread_of_a_normal_map_only_where_both_lie_alike` |
| 8 | `req_asset_018_a_model_goes_through_the_form_unchanged`, `req_asset_018_what_the_form_does_not_carry_is_returned_by_the_build` and `req_asset_044_the_second_coordinates_of_a_mesh_are_read` |

That the log names what is left out (criteria 5 and 6) was checked by inspection. The reader writes these lines, so a game sees them when it reads the file or builds its pack, and not when it reads the pack. The GPU tests draw the solid and the blended surface of a frame. The pass of the glow of bodies beside the screen, the pictures of reflection probes and the material views read a map at its own coordinate (criterion 4) by the same two functions of `texture_mapping.wgsl`; no test draws them with a second coordinate.

## Notes

Changes REQ-RND-010, criterion 6, which left out every texture on the second set of coordinates.

The direction of the turn in criterion 2 is that of the words of the extension ("counter-clockwise" in a picture of the coordinates with V downwards) and of the reference renderer of its authors. The matrix in the text of the extension, read by columns, turns the other way.

The second coordinate is in a vertex buffer of its own, so that a mesh without one pays nothing and the vertex keeps its 48 bytes.

Not covered:

- More than two coordinates for one material (criterion 5), and sets of coordinates after the second (criterion 6).
- A surface that is drawn with the repeats of its maps hidden (REQ-RND-085) reads all of them at the first coordinate.
- A `Material` on an entity that draws the mesh of a model is read at the coordinates of the mesh: its maps lie as those of the material of the file do.
- The thumbnails of the editor draw a mesh with the first set of coordinates of the file, without the transform.
- Transforms that change in time, and the sampler settings of the file (REQ-RND-010).
