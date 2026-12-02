# REQ-RND-003: Light direction follows the entity's rotation

| Field | Value |
|---|---|
| ID | REQ-RND-003 |
| Area | Rendering |
| Priority | Medium |
| Status | Proposed |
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

Needs a decision on the direction field of the light components: remove it, or keep it as a direction in the entity's local space. Either choice changes the scene format, so a decision record is required before work starts.
