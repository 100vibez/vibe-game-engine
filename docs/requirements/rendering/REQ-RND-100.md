# REQ-RND-100: Sprites have the blur of their own distance

| Field | Value |
|---|---|
| ID | REQ-RND-100 |
| Area | Rendering |
| Priority | High |
| Status | Implemented |
| Source | Issue #1343 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

With a lens on the camera, each sprite SHALL be blurred by its own distance and not by that of what is behind it. It SHALL keep its light. Falling snow SHALL leave no trails and lose no flakes. Without a lens nothing SHALL change.

## Rationale

A sprite writes no depth, so the lens of REQ-RND-099 blurred it like the things behind it. A snowflake just before the camera stayed small and hard, and one at the focus before a far wall got soft.

## Acceptance criteria

1. A sprite much smaller than its blur gets a disc with the diameter of the formula in REQ-RND-099, within 6 % or 1.5 pixels, before and behind the focus. At the focus it keeps its light within 0.01.
2. A blurred sprite keeps its light within 5 %, whether it is smaller or larger than its blur, and the tiles of a layer do too. A part of a sheet shows nothing of what is beside it. The light of a picture that comes nearer never jumps by more than 4 %.
3. A blurred sprite covers and adds only its share. The edges of a sharp wall behind it stay, and so does the disc of a lamp behind it.
4. Snow that falls and drifts, before a camera at rest and one that walks, has at most 3 % of its light where no flake is, and lacks at most 7 % of it. A thin flake does not smear what is behind it. A sprite of thin lines that moves is as clear as one at rest, also when it is blurred.
5. A text nearer than a sprite, or in front of everything, stays over the sprite.
6. Without `CameraLens` the passes and the picture are the same as before, also after a lens was there.

## Verification

| Criterion | How |
|---|---|
| 1, 3, 5, 6 | The `req_rnd_100_*` cases in `crates/vibe-engine/tests/render_features/camera_lens/sprites.rs`, on the GPU |
| 2 | Also `camera_lens/sprite_pictures.rs` |
| 4 | `camera_lens/snow.rs`: each moving frame is compared with the same places at rest |

## Notes

[ADR-0179](../../decisions/ADR-0179-the-lens-of-the-camera.md) has the method, the measured costs and the limits.
