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
7. When a game puts other data under the handle of a model, changes the data in place, or takes it out and puts other data in, the colliders made from the model get the shape of the new data, those that are there as well as those that are made later. It is the same when the engine reads a changed file of the model again. A collider that is there keeps its shape until the new one is cooked, while new data is on its way: while the model is read, or the shape of its new data is cooked. When the model is failed, the collider goes in that frame, with the warning of criterion 4. For data that a game made itself and took out there is no file: the engine looks for one, and the collider goes when that fails, some frames after the data. A collider without a shape gets one as soon as its model has data, also when its model had failed. A model that changes in every frame gives colliders too, which can be some frames behind.

## Verification

Tests in `crates/vibe-engine/tests/model_collider_wait.rs`: `req_phys_027_a_body_waits_for_the_model_of_its_collider` (criteria 1 and 2, with a reader that holds the file back), `req_phys_027_a_missing_file_gives_no_collider_and_one_log_line` (3), `req_phys_027_a_shape_that_cannot_be_made_is_reported_once` (4), `req_phys_027_the_collider_follows_the_model_that_the_entity_draws` (5) and `req_phys_027_removing_a_collider_that_waits_lets_the_body_go` (6). Criterion 7, in `crates/vibe-engine/tests/model_collider_changes.rs`: `req_phys_027_colliders_follow_a_model_that_a_game_replaces`, `…_changes_in_place` and `…_takes_out_and_puts_back`; `req_phys_027_a_collider_keeps_its_shape_until_the_new_one_is_cooked`; `req_phys_027_a_collider_stays_while_the_file_of_its_model_is_read_again`; `req_phys_027_a_shape_of_data_that_was_replaced_meanwhile_does_not_stay`; `req_phys_027_a_collider_stays_over_data_of_which_no_shape_can_be_made_for_a_moment`; `req_phys_027_a_model_that_changes_in_every_frame_gives_colliders`; `req_phys_027_a_model_taken_out_for_good_leaves_no_collider`; `req_phys_027_a_model_that_a_game_sets_to_failed_leaves_no_collider`; `req_phys_027_a_collider_whose_model_failed_follows_the_data_that_a_game_gives` and `…_follows_also_after_another_model_changed`; and for a body that sleeps on such a floor `req_phys_027_a_sleeping_body_falls_onto_a_floor_that_becomes_lower` and `req_phys_027_a_sleeping_body_is_lifted_by_a_floor_that_becomes_higher`. The warning: `req_phys_027_a_model_without_data_is_reported_once` in `model_collider_wait.rs`. A file that the engine reads again: `req_phys_027_a_collider_follows_a_model_file_that_is_read_again` in `crates/vibe-engine/src/asset_reload/tests.rs`. The tests collect the log with their own `log::Log`.

## Notes

Design choice: the body waits, disabled in the library, rather than falling without a collider. A dynamic body without a collider has no mass, and the step would move it with no contact; when the collider comes, the body would be somewhere else, perhaps under the floor. A disabled body keeps its place and its velocity, and joins the simulation when its collider is made.

A body does not wait for the collider of another entity. A crate with a box collider above a floor whose triangles are still cooked falls through it. A game that starts a level waits until `AssetQueue::is_idle` and `ModelColliders::is_idle`, or keeps `PhysicsConfig::paused` until then.

What is not drawn is not stood on: a collider does not outlive the data of its model, but a floor does not vanish while its file is read again. When a game takes the data of a model out that is still used, the engine reads its file again in the next frame ([REQ-ASSET-030](../assets/REQ-ASSET-030.md)), and only the reading shows whether there is one. So the collider of data that a game made itself goes after the time of one failed read, which depends on a thread. A game that needs the collider gone at once removes the `Collider` or the entity.

A collider that waits can get the shape of data that was replaced while it was cooked; the shape of the new data follows as soon as it is cooked. When no shape can be made of data that was replaced meanwhile, that is not reported, and the collider keeps what it has until the shape of the new data is there.

The collider in the library stays the same one, with the same handle, when it gets another shape. Its friction, restitution, density and whether it is a sensor are written again from the component, so a value that a game changed only in the library is lost then.

`ModelColliders::waiting` does not count a collider that has a shape and is to get another.

The marks `WaitingForAssets` and `FailedAssets` (REQ-ASSET-007) are about what is drawn, and do not count the model file that only a collider names.
