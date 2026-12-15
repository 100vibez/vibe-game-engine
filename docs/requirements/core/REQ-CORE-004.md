# REQ-CORE-004: Parent and child links stay consistent

| Field | Value |
|---|---|
| ID | REQ-CORE-004 |
| Area | Core runtime |
| Priority | High |
| Status | Verified |
| Source | Finding #14, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-core`, `vibe-ecs` |

## Requirement

The engine SHALL maintain `Parent` and `Children` as two views of one relationship: every hierarchy change made through the public API updates both sides.

## Rationale

`Parent` and `Children` are independent components that callers edit separately (`crates/vibe-core/src/systems/transform.rs`). Nothing keeps them in agreement.

## Acceptance criteria

1. Setting an entity's parent adds it to the new parent's `Children` and removes it from the old parent's.
2. Removing a parent link removes the entity from that parent's `Children`.
3. Despawning a parent either despawns its descendants or removes their `Parent`, as documented, and never leaves a link to a dead entity.
4. Making an entity a descendant of itself is rejected with an error.
5. `Children` lists the children in the order in which they got the parent, each once. Giving one parent n children, and taking them away one by one, takes time that grows linearly with n: with 50,000 children, at most twelve times the time with 10,000. The pull request gives the times.

## Verification

Tests named `req_core_004_*` in `crates/vibe-core/tests/hierarchy.rs`, on the world and on commands in a system: set, change, remove, despawn and the cycle case, and for criterion 5 the order of the children and a child listed once. The time of criterion 5 is measured by `req_core_004_time_for_many_children_of_one_parent` in `crates/vibe-ecs/tests/many_children.rs`, which is run by hand (`cargo test --release -p vibe-ecs --test many_children -- --ignored --nocapture`) and fails when a case is not linear.

## Notes

**As built (issue #289).** `Children` is written by the engine only. It follows `Parent` through two hooks of the ECS library on that component, so the two agree also when `Parent` is put with the other components of a new entity, put later, replaced or removed, and when the child is removed. A game cannot write `Children`: its list is not public, and it has no way to make one.

The operations with the check of criterion 4 are `World::set_parent`, `World::remove_parent`, `Commands::set_parent` and `Commands::remove_parent`. They join the lists of [REQ-CORE-008](REQ-CORE-008.md) and [REQ-CORE-009](REQ-CORE-009.md). The error is `HierarchyError`. Commands cannot give an error back, so they write it to the log.

For criterion 3, removing an entity removes every entity under it, with `World::despawn` and with `Commands::despawn`. Before, the entities under it stayed, with a `Parent` that named a dead entity.

Putting `Parent` as a component does not check for a cycle. [REQ-CORE-005](REQ-CORE-005.md) covers what happens then.

**Since issue #293.** Removing `Children` from an entity that still has children does not leave the two components in disagreement: the engine puts the list back.

**Since issue #883.** Adding a child to a list and taking one out cost the same time however many children the parent has. Before, both read the whole list, so 50,000 children of one parent took about half a second to add and as long to take away. The list keeps where each child is, and a child that leaves leaves a hole, which is closed when the holes are more than the children. The order is kept: a child that gets the same parent again goes to the end, as before.
