# REQ-RND-040: Blended objects are drawn in the order of their depth along the view

| Field | Value |
|---|---|
| ID | REQ-RND-040 |
| Area | Rendering |
| Priority | High |
| Status | Verified |
| Source | Issue #625; ADR-0014, decision 2 and rule 1 |
| Crates | `vibe-renderer`, `vibe-engine` |

## Requirement

The renderer SHALL draw blended objects from far to near by their depth along the direction in which the camera looks, and two objects at the same depth in an order that does not change from frame to frame.

## Rationale

`ObjectTable::list_back_to_front` in `crates/vibe-renderer/src/objects.rs` sorted blended objects by the distance of their centre to the position of the camera. A camera without perspective sees every object from the same direction, so the distance to its position says nothing about which of two objects is in front. A pane at the side of the picture was drawn behind a pane that is farther away and nearer to the middle.

In a 2D game the depth is the only thing that decides what is in front, and many things have the same depth. Objects at the same distance kept the order of the table, which is the order in which the ECS gives the entities. That order changes when another entity is removed, or when a component is added to one of the objects, so two overlapping pictures could change places without a reason that the player sees.

## Acceptance criteria

1. Of two blended objects, the one whose centre is farther along the direction in which the camera looks is drawn first, wherever they are in the picture.
2. Criterion 1 holds for cameras with and without perspective.
3. Two objects at the same depth are drawn in the order of their entities (the order of `Entity`): the one of the later entity is in front. The order is the same in every frame, also while the camera moves, and for a camera that is turned by 90° around an axis of the world.
4. The order of criterion 3 does not change when other entities are added or removed, or when an object gets or loses a component that does not change how it is drawn.
5. The texts in the world have the same order among each other.

## Verification

| Criterion | How |
|---|---|
| 1, 2 | `req_rnd_040_the_order_is_the_depth_and_not_the_distance` in `crates/vibe-renderer/src/objects/blended/tests.rs`, and the pictures of `req_rnd_040_the_nearer_pane_is_in_front_also_at_the_side` in `crates/vibe-engine/tests/render_features/blended_order.rs`, with both projections |
| 3 | `req_rnd_040_things_at_the_same_depth_are_in_the_order_of_their_entities` and `req_rnd_040_a_turned_camera_that_moves_keeps_the_order_of_equal_depths` in `blended/tests.rs` |
| 3, 4 | The pictures of `req_rnd_040_panes_at_the_same_depth_keep_their_order` in `blended_order.rs` |
| 5 | `req_rnd_040_texts_in_the_world_have_the_same_order` in `blended_order.rs` |

## Notes

**The order of entities.** An entity keeps its place in this order as long as it exists, whatever happens to others, and needs nothing from the game. In a world where nothing was removed yet, it is the order in which the entities were made. A new entity can take the number of a removed one, so a game that cares which of two things is in front gives them different depths. The frame is drawn from the first active camera in the same order (REQ-RND-033).

**Parts of one entity** at the same depth, such as the parts of a model, keep the order that they have in the file.

**Depth without rounding.** The depth is measured from the origin of the world and not from the camera, so that the position of the camera adds no rounding. A part of the direction of the camera below one millionth counts as 0. A camera that is turned by 90° has such parts, and things at the same depth would then differ a little. For a camera at any other angle, "the same depth" is a matter of the last digit, and only different depths give an order that a game can rely on.

**Texts and objects** are still sorted apart: texts are drawn after all blended objects (REQ-TEXT-006).

Large or intersecting objects can still be drawn in the wrong order, because each has one depth.
