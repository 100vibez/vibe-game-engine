# REQ-CORE-016: The world transform of an entity is computed once in a frame, for what changed, and every part reads it

| Field | Value |
|---|---|
| ID | REQ-CORE-016 |
| Area | Core |
| Priority | High |
| Status | Verified |
| Source | Issue #279; decisions 2 to 7 of `docs/decisions/ADR-0012-ecs-border.md`, and step 3 of its order |
| Crates | `vibe-core`, `vibe-engine`, `vibe-scene` |

## Requirement

The engine SHALL compute the world transform of every entity that has a `Transform` in one place, once in a frame and only where something changed, and every part of the engine that needs the place of an entity in the world SHALL read that result. Systems of the phase `FixedStep`, which runs before `Derive`, are the exception: they MAY compute the place themselves.

## Rationale

The world transform is computed in two places that do not know of each other. `propagate_transforms` writes `GlobalTransform` for every entity in every frame, whether it moved or not, and only for an entity to which the game added the component by hand. The code that reads the world for the renderer does not use the result: for every mesh, light and camera it follows `Parent` upwards and multiplies the `Transform`s again (`world_transform` in `crates/vibe-engine/src/render/extraction.rs`). So the work is done twice, a large scene that stands still costs the same as one that moves, and a part that wants to know what moved has nothing to ask.

The two places also read the hierarchy in different ways: one walks down through `Children`, the other up through `Parent`. When the two components do not agree, a system of the game and the picture see the entity in different places.

## Acceptance criteria

1. Every entity that has a `Transform` has a `GlobalTransform` at the end of the phase `Derive` of the frame in which it got the `Transform`. A game does not add it.
2. At the end of `Derive`, the `GlobalTransform` of an entity is its `Transform` when it has no `Parent`, and the world transform of its parent multiplied by its `Transform` when it has one. A parent that has no `Transform` counts as one that does not move anything.
3. The hierarchy that counts is the one that `Parent` says. An entity is in the right place whether or not the `Children` of its parent lists it.
4. The world transform of an entity is computed again in a frame only when one of these is true since the frame before, for the entity or for one of its ancestors: its `Transform` changed; its `Parent` was put, changed or removed; it is new.
5. A `GlobalTransform` counts as changed only in a frame in which it was computed again. A system with `Changed<GlobalTransform>` gets the entities that moved in the world, and no others.
6. In a frame in which nothing of criterion 4 is true, no world transform is computed.
7. In a world of 100,000 entities with a `Transform`, a tenth of them under a parent, the system takes less than a tenth of the time in a frame in which 100 of them moved than in a frame in which all of them moved. The pull request gives both times.
8. The code that reads the world for the renderer takes the place of every mesh, light and camera from `GlobalTransform`. No code of the workspace outside the system of this requirement multiplies `Transform`s along the hierarchy, except systems of `FixedStep`: physics places bodies and colliders that way ([REQ-PHYS-005](../physics/REQ-PHYS-005.md), [REQ-PHYS-006](../physics/REQ-PHYS-006.md)).
9. The pictures of the picture tests of the renderer do not change.
10. The system runs in `Derive` ([REQ-CORE-001](REQ-CORE-001.md)) and ends for any contents of `Parent` and `Children` ([REQ-CORE-005](REQ-CORE-005.md)).

## Verification

Tests named `req_core_016_*` in `crates/vibe-core/tests/`, each with an app and frames: criteria 1 and 2 with a chain of three entities; criterion 3 with a child that no `Children` lists; criteria 4 to 6 with a system that counts the entities of `Changed<GlobalTransform>` in frames where nothing moved, one entity moved, a parent moved, a parent link changed and was removed. Criterion 7 is measured with an example program of `vibe-core`. Criterion 8 is `camera_view_follows_the_parent` in `crates/vibe-engine/src/render/extraction/tests.rs`, which moves a parent and reads what is given to the renderer, and a search of the workspace for a second walk of the hierarchy. Criterion 9 is the picture tests.

## Notes

**The exception of `FixedStep`.** Physics runs in `FixedStep`, before `Derive` has computed `GlobalTransform` for the frame. To create a body where its entity is, it multiplies the `Transform`s along `Parent` itself (`place_of` in `crates/vibe-physics/src/place.rs`, since #308). Reading `GlobalTransform` there would give the place of the frame before, and nothing for an entity that is new. The maintainer accepted this exception on 2026-12-09 (issue #334). A helper in `vibe-core` that both use is possible later; it would not change what this requirement asks.

**What this does not cover.** The editor draws its handles from its own document; it has its own study (step 8).

**The order with the other three.** [REQ-CORE-004](REQ-CORE-004.md) makes `Children` agree with `Parent`, which is what lets the system of criterion 4 go down from a parent that moved and not look at every entity. The proposal is to implement REQ-CORE-004 and REQ-CORE-005 first, in one pull request, and this requirement with REQ-CORE-001 in the next. Criterion 3 holds either way: it says what is right when the two components do not agree.

**The numbers of criterion 7** are a choice for the maintainer. They say that standing still is cheap; they do not say how fast a frame is in which everything moves. Computing on several threads is not asked for here.

`GlobalTransform` and `propagate_transforms` keep their names.

**As built (issue #293).** `GlobalTransform` is a component that `Transform` requires, so the engine adds it with the `Transform`, in any way the `Transform` is put. `propagate_transforms` starts from the entities whose `Transform` or `Parent` changed or was removed, and goes down from each through `Children`. A child that a list names is computed only when its `Parent` names that parent.

For criterion 3, the only way for code outside the engine to make `Children` miss a child is to remove the component from the parent. The engine puts it back then, with the children that still name the entity as their parent. So the two components agree, and the test of the criterion removes the list and moves the parent.

For criterion 7, on the machine of the pull request (`cargo run --release -p vibe-core --example transform_speed`): all moved 2.1 ms, 100 moved 0.08 ms, none moved 0.07 ms. The program ends with an error when the part is not under a tenth. Before this change a frame of the same world took 1.7 ms, moved or not; so a frame in which every entity moves is now about a fifth slower, and a frame in which few move is more than twenty times faster.

For criterion 8, `world_transform` in `crates/vibe-engine/src/render/extraction.rs` reads `GlobalTransform`. A world without a frame, as that of the headless renderer, calls `vibe_core::systems::compute_global_transforms` before it is read. One thing changes for a game: a directional light that has no `Transform` and is under a parent no longer takes the rotation of that parent, because an entity without a `Transform` has no world transform. With a `Transform` it follows the parent as before.

A parent that loses its `Transform` counts from then on as one that moves nothing, and what is under it is computed again.
