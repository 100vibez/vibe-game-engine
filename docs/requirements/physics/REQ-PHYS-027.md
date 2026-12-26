# REQ-PHYS-027: Before its model is loaded a collider waits, and its body does not move

| Field | Value |
|---|---|
| ID | REQ-PHYS-027 |
| Area | Physics |
| Priority | High |
| Status | Verified |
| Source | Issue #582; [ADR-0030](../../decisions/ADR-0030-colliders-from-models.md) |
| Crates | `vibe-physics`, `vibe-engine` |

## Requirement

While the model of a collider made from a model (REQ-PHYS-025) is not loaded, or its shape is not cooked, the entity SHALL have no collider and its body SHALL NOT move. When no shape can be made of the model, the entity SHALL have no collider, its body SHALL move as a body without a collider, and the reason SHALL be logged once.

## Rationale

A model is read and decoded on other threads (REQ-ASSET-009), and frames go on in the meantime. A crate whose hull is not there yet would fall through the floor, or fall with no mass. A collider that cannot be made at all must be visible to the author, without a line in the log in every frame.

## Acceptance criteria

1. While the file of the model is not read, a dynamic body whose collider is the convex hull of the model it draws has no collider, is disabled in the library, and stays at its place for 60 steps. `ModelColliders::waiting` counts it.
2. Once the model is loaded and the shape cooked, the entity has a collider, its body is enabled and falls, and `ModelColliders::waiting` is 0.
3. A model file that is missing gives no collider to the entities that name it, one through its `Mesh` and one in its `Collider`. Their bodies are enabled. The log has one line that names the file: the line of the loader, for the file (REQ-ASSET-008).
4. A mesh that the model does not have, and an entity whose collider is made from the model it draws while it draws a primitive mesh, give no collider. For each entity the log has one warning that names the entity and the reason, after 30 more steps too.
5. When the entity draws another model, the collider waits and is made from the new model. When it draws no model any more, it has no collider, with a warning.
6. Removing a `Collider` that waits lets its body move: the body is enabled, and nothing waits.
7. When a game puts other data under the handle of a model, changes the data in place, or takes it out and puts other data in, the colliders made from the model get the shape of the new data, those that are there as well as those that are made later. A collider that is there keeps its shape until the new one is cooked. A model that changes in every frame gives colliders too, which can be some frames behind.

## Verification

Tests in `crates/vibe-engine/tests/model_collider_wait.rs`: `req_phys_027_a_body_waits_for_the_model_of_its_collider` (criteria 1 and 2, with a reader that holds the file back), `req_phys_027_a_missing_file_gives_no_collider_and_one_log_line` (3), `req_phys_027_a_shape_that_cannot_be_made_is_reported_once` (4), `req_phys_027_the_collider_follows_the_model_that_the_entity_draws` (5) and `req_phys_027_removing_a_collider_that_waits_lets_the_body_go` (6). Criterion 7: the tests in `crates/vibe-engine/tests/model_collider_changes.rs`. The tests collect the log with their own `log::Log`.

## Notes

Design choice: the body waits, disabled in the library, rather than falling without a collider. A dynamic body without a collider has no mass, and the step would move it with no contact; when the collider comes, the body would be somewhere else, perhaps under the floor. A disabled body keeps its place and its velocity, and joins the simulation when its collider is made.

A body does not wait for the collider of another entity. A crate with a box collider above a floor whose triangles are still cooked falls through it. A game that starts a level waits until `AssetQueue::is_idle` and `ModelColliders::is_idle`, or keeps `PhysicsConfig::paused` until then.

While a model that a game took out has no data, its colliders keep their shape. When it has data again, they follow it. A collider that waits can get the shape of data that was replaced while it was cooked; the shape of the new data follows as soon as it is cooked.

`ModelColliders::waiting` does not count a collider that has a shape and is to get another.

The marks `WaitingForAssets` and `FailedAssets` (REQ-ASSET-007) are about what is drawn, and do not count the model file that only a collider names.
