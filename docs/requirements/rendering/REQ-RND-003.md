# REQ-RND-003: Light direction follows the entity's rotation

| Field | Value |
|---|---|
| ID | REQ-RND-003 |
| Area | Rendering |
| Priority | Medium |
| Status | Accepted |
| Source | Split from REQ-RND-002 during review of the implementation |
| Crates | `vibe-engine`, `vibe-renderer` |

## Requirement

The direction of a directional or spot light SHALL be determined by the world rotation of its entity, so that rotating the entity or any of its ancestors turns the light.

## Rationale

Light direction is stored as a field of the light component and is extracted unchanged (`collect_lights` in `crates/vibe-engine/src/render/extraction.rs`). Rotating a light's entity, or a parent it is attached to, has no effect on where the light points. A spot light attached to a moving object keeps its original direction.

## Acceptance criteria

1. A spot light whose entity is rotated 90° about +Y illuminates along the rotated direction.
2. A spot light that is a child of a rotating parent turns with the parent.
3. A directional light whose entity is rotated casts light and shadows along the rotated direction.
4. A light on an entity with identity rotation points in the documented default direction.

## Verification

Unit tests on `collect_lights` asserting the extracted direction for rotated and parented lights, and a rendering feature test for criterion 1.

## Notes

The `direction` field of the light components stays and is interpreted in the entity's local space. See `docs/decisions/ADR-0001-light-direction.md` for the alternative and the consequences. Scene files do not change.
