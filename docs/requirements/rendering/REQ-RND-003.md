# REQ-RND-003: Light direction follows the entity's rotation

| Field | Value |
|---|---|
| ID | REQ-RND-003 |
| Area | Rendering |
| Priority | Medium |
| Status | Verified |
| Source | Split from REQ-RND-002 during review of the implementation |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

The direction of a directional or spot light SHALL be determined by the world rotation of its entity, so that rotating the entity or any of its ancestors turns the light.

## Rationale

Before this was implemented, light direction was extracted unchanged from the light component. Rotating a light's entity, or a parent it was attached to, had no effect on where the light pointed. A spot light attached to a moving object kept its original direction.

## Acceptance criteria

1. A spot light whose entity is rotated 90° about +Y illuminates along the rotated direction.
2. A spot light that is a child of a rotating parent turns with the parent.
3. A directional light whose entity is rotated casts light and shadows along the rotated direction.
4. A light on an entity with identity rotation points in the documented default direction.

## Verification

| Criterion | Test |
|---|---|
| 1 | `light_direction_follows_the_entity_rotation` in `crates/vibe-engine/src/render/extraction/light_direction_tests.rs`, `spot_light_turns_with_its_entity_and_parent` in `crates/vibe-engine/tests/render_features/lighting.rs` |
| 2 | `light_direction_follows_all_ancestors` in `crates/vibe-engine/src/render/extraction/light_direction_tests.rs`, and the same rendering test |
| 3 | `light_direction_follows_the_entity_rotation`, and `directional_shadows_turn_with_the_light_entity` in `crates/vibe-engine/tests/render_features/shadows.rs` |
| 4 | `lights_without_rotation_point_down_by_default` in `crates/vibe-engine/src/render/extraction/light_direction_tests.rs` |

## Notes

The `direction` field of the light components stays and is interpreted in the entity's local space. See `docs/decisions/ADR-0001-light-direction.md` for the alternative and the consequences. Scene files do not change.
