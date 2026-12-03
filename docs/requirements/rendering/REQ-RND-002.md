# REQ-RND-002: Meshes and lights are drawn at their world position

| Field | Value |
|---|---|
| ID | REQ-RND-002 |
| Area | Rendering |
| Priority | Critical |
| Status | Verified |
| Source | Finding #2, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-engine` |

## Requirement

Render extraction SHALL use each entity's world transform (its own transform combined with those of all its ancestors) for meshes and for the position of point and spot lights, so that a child entity is drawn relative to its parent.

## Rationale

At the time of the review extraction read the local `Transform`, so parenting had no visual effect.

## Acceptance criteria

1. A mesh that is a child of a translated parent is drawn at the combined world position.
2. A point or spot light that is a child of a translated parent lights the scene from the combined world position.
3. An entity without a parent is drawn at its own transform.

## Verification

| Criterion | Test |
|---|---|
| 1 | `child_entities_follow_their_parent` in `crates/vibe-engine/tests/render_features/camera_and_meshes.rs` |
| 2 | `point_and_spot_lights_follow_their_parent` in `crates/vibe-engine/src/render/extraction/tests.rs` |
| 3 | Covered by every other rendering feature test, none of which uses parents |

## Notes

Implemented by `world_transform` in `crates/vibe-engine/src/render/extraction.rs`, which walks the `Parent` chain at extraction. It does not read `GlobalTransform`, so it does not depend on REQ-CORE-001. The walk does not terminate on a cyclic `Parent` chain; see REQ-CORE-005.

The direction of a light is covered separately by REQ-RND-003.
