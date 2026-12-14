# REQ-RND-042: A point of the picture is turned into a point of the world, and back

| Field | Value |
|---|---|
| ID | REQ-RND-042 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #626; ADR-0014, capability "Input" |
| Crates | `vibe-renderer`, `vibe-engine`, `vibe-editor` |

## Requirement

The engine SHALL tell which ray of the world is seen at a point of a picture, and at which point of the picture a point of the world is, for cameras with and without perspective.

## Rationale

A game has to know what the player clicked or touched, and where on the screen the name of a thing in the world goes. The engine gave the place of the mouse in pixels and nothing to go on with. Each game would have repeated what the renderer does with the place, the projection and the size of the picture, and only the editor had a function for it (`screen_to_ray` in `crates/vibe-editor/src/picking.rs`).

## Acceptance criteria

1. The corners of the picture are the corners of the view: the ray there is the edge of what the camera shows, at any shape of the picture. Points are in pixels from the top left corner, as `Mouse::position` and the positions of touches are.
2. A point of the world is given the place where the picture shows it, and every point of a ray the place that the ray was asked for, also for a camera that is turned, and for points outside the picture.
3. A point nearer than the near plane of the camera has no place in the picture. So nothing behind the camera has one, unless the near plane of a camera without perspective is behind it.
4. A ray tells where it meets a plane, and nothing when the plane is behind its origin or parallel to it.
5. The scale of the camera's place does not count, as in the picture. A picture without a width or a height gives finite numbers.
6. In a game, the systems of a frame get the view of the active camera as it was in the last picture, also when the camera has a parent or moves in that frame.
7. Before the first picture, and while no camera is active, there is no such view.
8. The viewport of the editor uses the same code.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_rnd_042_the_edges_of_the_picture_are_the_edges_of_the_view` in `crates/vibe-renderer/src/camera_view/tests.rs` |
| 2 | `req_rnd_042_every_point_of_a_ray_is_shown_where_the_ray_was_asked_for` and `req_rnd_042_a_point_is_where_the_matrices_of_the_picture_put_it` there. On the GPU, `req_rnd_042_a_point_of_the_world_is_where_the_picture_shows_it` in `crates/vibe-engine/tests/render_features/camera_view.rs` looks for two spheres in pictures of two shapes |
| 3 | `req_rnd_042_what_is_before_the_near_plane_has_no_place_in_the_picture` and `req_rnd_042_a_negative_near_plane_shows_what_is_behind_the_position` |
| 4 | `req_rnd_042_a_ray_meets_only_the_planes_in_front_of_it` |
| 5 | `req_rnd_042_the_scale_of_the_camera_does_not_count` and `req_rnd_042_a_picture_without_a_size_gives_finite_numbers` |
| 6 | `req_rnd_042_a_frame_finds_points_in_the_picture_that_the_player_sees`, `req_rnd_042_a_camera_under_a_parent_is_found_in_the_world` and `req_rnd_042_the_mouse_is_found_in_the_world` in `crates/vibe-engine/tests/camera_view.rs` |
| 7 | `req_rnd_042_without_a_picture_or_an_active_camera_there_is_no_view` there |
| 8 | Inspection of `View` in `crates/vibe-editor/src/shell/viewport/mod.rs`, and the tests of the viewport's tools (REQ-EDITOR-024 and REQ-EDITOR-025), which click and drag through it |

## Notes

Which object or sprite is under a point is not part of this. For bodies, `PhysicsWorld::ray_cast` takes the origin and the direction of the ray.

A point that something hides, or that is farther away than the camera draws, has a place in the picture: a game can point to what the player cannot see yet.
