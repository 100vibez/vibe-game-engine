# REQ-RND-167: Ground on a mesh keeps the density of its scans near the camera

| Field | Value |
|---|---|
| ID | REQ-RND-167 |
| Area | Rendering |
| Priority | High |
| Status | Accepted |
| Source | Issue #1305, from a forest floor beside a road whose one baked picture is a smear at the eye of a driver |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-assets`, `vibe-editor` |

## Requirement

A material of a model SHALL be able to name layers of scanned ground that repeat, and a mask that says where each of them lies. Near the camera the mesh SHALL then show these layers, with their own colour, relief, roughness and occlusion, and far away the baked maps of the material. A material that names none SHALL keep its picture.

## Rationale

One picture for a whole bank of a road has to cover hundreds of square metres. A picture of 4096 pixels over 120 m has 34 pixels for each metre, and a driver looks at the bank from 3 m, where a screen shows several hundred. The scans have 320 to 640 pixels a metre, but only while they repeat. So the unique picture says what lies where, in few pixels, and the scans say what it looks like.

## Acceptance criteria

1. The `extras` of a material in a glTF file name the layers: a texture for the mask, the layer of each of its four channels, and a set of 1 to 16 layers, each with a texture of the colour, a texture of the detail and the metres that one repeat covers. What cannot be read is reported with the name of the material and left out, and the material is drawn with its baked maps. The form is in [Materials](../../rendering/materials.md#ground-in-layers).
2. Up to four layers of the set lie on one mesh. A pixel mixes them by the mask and by their heights: of two layers with the same share the higher one is seen, within a narrow band of heights both are, and a layer whose share ends leaves no line.
3. The second set of texture coordinates counts metres. The normals of a layer lean on the mesh as its picture says, also when the baked maps lie on the same coordinates with a turn, a scale or an offset of their own.
4. The layers fade into the baked maps over the last quarter of their reach. Beyond it the picture is that of the material without layers.
5. `RenderConfig::ground_layers` and the settings of a project choose the reach and the number of layers that a pixel mixes, as the table below says.
6. The layers take the broad tone of the baked colour, as much of it as the material says, and all of it if it says nothing: on average over a place they have the colour of the bake there, and their own detail in it.
7. Lighting without a G-buffer, the reflection probes, the bounced light, the rays and the mirrored view of water draw the baked maps.
8. A set is on the GPU once, however many materials show it.
9. A scene without such a material gives the picture that it gave before.

## The levels of quality

| Level | Layers on a pixel (`GroundLayers::of`) | Reach |
|---|---|---|
| Low | None: the baked maps | |
| Medium | The two with the greatest shares | 40 m |
| High, Ultra | Four | 80 m |

## Limits

- **Four layers on one mesh.** A set can have 16, and each mesh chooses four of them.
- **One size.** All colours of a set have one size and one format, and all details as well.
- **Two placements.** A mesh carries two sets of coordinates. The mask and the baked colour lie on the first one as it is.
- **Repeats.** A layer repeats every few metres, and nothing hides that yet but the mask, the tone of the bake and what grows on the ground.
- **Terrain.** The height field does not use the layers yet (#1620). The function that mixes them asks for a place, shares and layers and knows nothing of a mesh.

## Verification

| Criterion | How |
|---|---|
| 1 | `crates/vibe-assets/src/gltf_loader/tests/ground.rs`, and `crates/vibe-assets/src/model/tests.rs` for the kept form |
| 2 | `req_rnd_167_the_mask_and_the_heights_choose_the_layer` in `crates/vibe-engine/tests/render_features/ground_layers.rs` |
| 3 | `req_rnd_167_normals_of_a_layer_lean_as_its_picture_says` there, and `crates/vibe-assets/src/gltf_loader/tests/placement.rs` |
| 4 | `req_rnd_167_layers_are_drawn_near_and_the_baked_maps_far_away` |
| 5 | `req_rnd_167_a_project_chooses_the_layers_of_ground` in `crates/vibe-renderer/src/render_choices/tests.rs`, `req_rnd_167_the_levels_of_quality_of_ground_layers` in `slots.rs` |
| 6 | `req_rnd_167_layers_take_the_tone_of_the_bake_and_keep_their_detail` |
| 7 | `req_rnd_167_forward_lighting_draws_the_baked_maps` for lighting without a G-buffer. The others have no version of their shader with layers |
| 8 | `req_rnd_167_a_set_is_on_the_gpu_once_and_is_made_again_with_its_pictures` in `crates/vibe-engine/src/render/textures/ground.rs`; `req_rnd_167_a_layer_shows_the_picture_of_before_until_the_new_one_is_there` in `reload_tests/store_changes.rs` for a picture that changes |
| 9 | `scripts/same_pictures.sh` against `develop`: 41 pictures without a difference |
