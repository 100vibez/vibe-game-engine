# REQ-RND-001: Camera view follows the camera's world transform

| Field | Value |
|---|---|
| ID | REQ-RND-001 |
| Area | Rendering |
| Priority | Critical |
| Status | Verified |
| Source | Finding #1, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-engine` |

## Requirement

The renderer SHALL derive the view matrix from the camera entity's world transform (its own transform combined with those of all its ancestors), so that the camera's position and rotation both determine what is drawn.

## Rationale

At the time of the review the view matrix was built with `look_at_rh(position, Vec3::ZERO, Vec3::Y)`: camera rotation was ignored and every camera looked at the world origin.

## Acceptance criteria

1. A camera aimed at a point away from the world origin shows that point at the centre of the image.
2. A camera that is a child of a moving entity produces a view matrix that follows the parent.
3. A camera placed exactly at the world origin produces a finite view matrix (no NaN).
4. The view position passed to shading equals the camera's world position.

## Verification

| Criterion | Test |
|---|---|
| 1 | `camera_looks_at_its_target` in `crates/vibe-engine/tests/render_features/camera_and_meshes.rs` |
| 2 | `camera_view_follows_the_parent` in `crates/vibe-engine/src/render/extraction/tests.rs` |
| 3 | `camera_at_the_origin_has_a_finite_view` in the same file |
| 4 | `shading_uses_the_world_position_of_the_camera` in the same file |

## Notes

Implemented in `collect_camera_data` (`crates/vibe-engine/src/render/extraction.rs`), which inverts the camera's world rotation and translation. The world transform is the `GlobalTransform` that `propagate_transforms` wrote in the frame ([REQ-CORE-016](../core/REQ-CORE-016.md)), as for meshes (REQ-RND-002).
