# REQ-EDITOR-222: The picture of a model in Assets is lit by a studio light on a mid-grey background

| Field | Value |
|---|---|
| ID | REQ-EDITOR-222 |
| Area | Editor |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #794; `docs/editor/design.md`, "Assets" |
| Crates | `vibe-editor` |

## Requirement

The picture of a model that the Assets pane shows SHALL show the model lit from three sides by a light of its own, in the colours of its material, on a mid-grey background, and framed so that the model fills the picture.

## Rationale

The pictures of models were drawn with the colours of their textures read as linear values and written into a target without the sRGB curve, on a transparent background that the tile shows as `bg.input`. A dark model such as the demo's iron gate was black on near-black, and its thin bars disappeared into the steps of the edges.

A studio light is the light of product photography: a key light from above at one side of the camera, a fill light at the other side, weaker so that the shade keeps its shape, and a light from behind that draws the outline. A mid-grey background shows dark and bright models alike.

## Acceptance criteria

1. The background of the picture is a neutral grey, between 30% and 50% in sRGB, the same at every edge.
2. A white cube shows three faces of different brightness, none black and none white: the face towards the key light is the brightest, and the darkest still has at least a quarter of its brightness.
3. The colours of a texture are read and written with the sRGB curve: a texture of sRGB 188 (linear 0.5) on a face that the key light reaches gives a value from 140 to 230; read and written without the curve, it gave less than 130.
4. The model fills the picture: its larger extent is at least 85% of the side of the picture, it is centred within 2% of that side, and a round model fills it as well as a box.
5. The edges of the model are smoothed: a picture has values between the model and the background along an edge.
6. A surface whose material has holes (alpha mode `MASK`) shows the background through them, and a surface marked double-sided is drawn from behind.
7. Pictures drawn before this change are not shown again: the folder of the cache of model pictures has a new name.

## Verification

| Criterion | Test |
|---|---|
| 1, 2, 4, 5 | `req_editor_222_a_white_cube_on_mid_grey` in `crates/vibe-editor/tests/model_thumbnails/studio.rs`, which draws a white cube with the GPU as the Assets pane does and measures the picture that it keeps |
| 2 | `req_editor_222_the_studio_light_has_a_key_a_fill_and_a_light_from_behind` in `crates/vibe-editor/src/mesh_thumbnails/tests.rs` |
| 3, 6 | `req_editor_222_textures_holes_and_backs` in `crates/vibe-editor/tests/model_thumbnails/studio.rs` |
| 4 | `req_editor_222_the_camera_frames_the_points_of_the_model` and `req_editor_222_a_ball_fills_the_picture` in `crates/vibe-editor/src/mesh_thumbnails/tests.rs` |
| 7 | Inspection of `MODEL_PICTURES_DIR` in `crates/vibe-editor/src/thumbnails/mesh.rs` |

The tiles of the demo's models are checked by eye on screenshots of the editor.
