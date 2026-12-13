# REQ-PHYS-028: The shape of a large mesh is cooked without holding up a frame

| Field | Value |
|---|---|
| ID | REQ-PHYS-028 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #582; [ADR-0030](../../decisions/ADR-0030-colliders-from-models.md) |
| Crates | `vibe-engine`, `vibe-physics` |

## Requirement

The shape of a collider made from a model (REQ-PHYS-025) SHALL be cooked off the thread that runs the frame, so that no frame takes as long as the cooking of a large mesh. The entities with the same model, mesh and kind SHALL share one cooked shape.

## Rationale

Cooking triangles builds a tree of boxes over them and joins their vertices; for a floor of 320 000 triangles this takes about 130 ms on the machine of the maintainer (Apple M5, `cargo test` profile), eight frames at 60 Hz. Done in a frame, it freezes the picture whenever a level loads a large model. Textures are decoded on threads for the same reason (REQ-ASSET-009).

## Acceptance criteria

1. With a floor of 320 000 triangles, scaled by (2, 1, 2), no frame from the spawn of the entity until it has its collider takes longer than half of the time that cooking the same triangles takes on the thread of the test. Both times are measured in the same test and printed. The collider then reaches the scaled size.
2. Three entities with the same model, mesh and kind, at the scale 1, have colliders whose shapes share their data in the library. The convex hull of the same model is a shape of its own.

## Verification

Tests in `crates/vibe-engine/tests/model_collider_cooking.rs`: `req_phys_028_a_large_mesh_is_cooked_without_holding_up_a_frame` (criterion 1) and `req_phys_028_entities_with_the_same_model_share_one_shape` (criterion 2). On the M5 the first printed 133 ms for cooking alone and 6.1 ms for the longest of 581 frames.

## Notes

Cooking runs on one thread of the engine, `vibe-colliders`, which gets the data of the model from its store without a copy. On a platform without threads, a shape is cooked in the frame in which its model is loaded.

What stays on the thread of the frame is the work of physics when it makes the collider: the copy of a shape whose scale is not 1, and the mass of the shape. Both take time in proportion to the number of triangles; the longest frame of criterion 1 has them.

Several shapes are cooked one after the other, on the one thread. A level with many large models has its colliders one after another, not all at once.
