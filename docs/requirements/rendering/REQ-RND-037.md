# REQ-RND-037: A program learns what a picture shows and what is missing in it

| Field | Value |
|---|---|
| ID | REQ-RND-037 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #321; REQ-EDITOR-068, REQ-EDITOR-071; ADR-0020 |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

A program that draws a scene with `SceneRenderer` SHALL be able to get the depth and the shapes of what the picture shows, and the names of what the picture should show and does not.

## Rationale

The editor draws a grid and a line around the selection over the picture of the engine, and things in front of the grid have to hide it. It also has to tell the user about a model that could not be read. Before, the depth of a frame could not be reached from outside, and what was missing was only in the log.

## Acceptance criteria

1. The program gets the depth of the last picture in a depth texture of its own, of any size: at each pixel the depth of the nearest thing that hides what is behind it, and the far end where there is none. A hole of a material with an alpha cutoff and a thing that is transparent hide nothing.
2. The program gets the same for chosen entities alone, with their whole shape: also where another thing hides them, and also when they are transparent.
3. The depth is the same in every frame while nothing moves, also with temporal anti-aliasing.
4. The picture is the same whether the program asks for the depth or not.
5. The program gets the name of each file that the shown scene names and that could not be read, with the reason, for models and for pictures. The rest of the scene is drawn. After a scene that no longer names the file, the name is gone.
6. When the GPU has no room for all entities, the ones that fit are drawn and the program gets the ids of the others. A model is drawn whole or not at all.

## Verification

Tests named `req_rnd_037_*` in `crates/vibe-engine/tests/render_features/`.

| Criterion | Test |
|---|---|
| 1, 4 | `scene_depth.rs`: `req_rnd_037_the_depth_is_that_of_the_solid_things_in_the_picture` |
| 2 | `scene_depth.rs`: `req_rnd_037_the_depth_of_an_entity_is_its_whole_shape` |
| 3 | `scene_depth.rs`: `req_rnd_037_temporal_anti_aliasing_does_not_move_the_depth` |
| 5 | `scene_missing.rs`: `req_rnd_037_the_files_that_cannot_be_read_are_named` |
| 6 | `scene_missing.rs`: `req_rnd_037_entities_without_room_are_left_out_and_named`, `req_rnd_037_a_model_is_drawn_whole_or_left_out` |

## Notes

The room of a GPU is the size of the largest buffer that it can bind, with 256 bytes for each material of each entity: 524 288 for the 128 MiB that every GPU has to allow. A test sets a smaller limit. An entity is also left out when no mesh of its model could be made, because the GPU had no memory for it or the file has no triangles.

Text in the world and the sky are not in the depth.
