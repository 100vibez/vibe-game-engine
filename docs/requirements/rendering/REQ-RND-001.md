# REQ-RND-001: Camera view follows the camera's world transform

| Field | Value |
|---|---|
| ID | REQ-RND-001 |
| Area | Rendering |
| Priority | Critical |
| Status | Proposed |
| Source | Finding #1, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-engine` |

## Requirement

The renderer SHALL derive the view matrix from the inverse of the camera entity's `GlobalTransform`, so that the camera's position and rotation both determine what is drawn.

## Rationale

The view matrix is built with `look_at_rh(position, Vec3::ZERO, Vec3::Y)` (`crates/vibe-engine/src/render/extraction.rs:185`). Camera rotation is ignored and every camera looks at the world origin.

## Acceptance criteria

1. A camera at the origin rotated 90° about +Y produces a view matrix whose forward axis is the rotated forward axis, not the direction to the world origin.
2. A camera that is a child of a moving entity produces a view matrix that follows the parent.
3. A camera placed exactly at the world origin produces a finite view matrix (no NaN).
4. The view position passed to shading equals the camera's world position.

## Verification

Unit tests on `collect_camera_data` comparing the returned view matrix with the expected inverse world matrix for rotated, translated and parented cameras.
