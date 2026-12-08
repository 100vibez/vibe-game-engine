# REQ-CORE-004: Parent and child links stay consistent

| Field | Value |
|---|---|
| ID | REQ-CORE-004 |
| Area | Core runtime |
| Priority | High |
| Status | Verified |
| Source | Finding #14, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-core` |

## Requirement

The engine SHALL maintain `Parent` and `Children` as two views of one relationship: every hierarchy change made through the public API updates both sides.

## Rationale

`Parent` and `Children` are independent components that callers edit separately (`crates/vibe-core/src/systems/transform.rs`). Nothing keeps them in agreement.

## Acceptance criteria

1. Setting an entity's parent adds it to the new parent's `Children` and removes it from the old parent's.
2. Removing a parent link removes the entity from that parent's `Children`.
3. Despawning a parent either despawns its descendants or removes their `Parent`, as documented, and never leaves a link to a dead entity.
4. Making an entity a descendant of itself is rejected with an error.

## Verification

Tests named `req_core_004_*` in `crates/vibe-core/tests/hierarchy.rs`, on the world and on commands in a system: set, change, remove, despawn and the cycle case.

## Notes

**As built (issue #289).** `Children` is written by the engine only. It follows `Parent` through two hooks of the ECS library on that component, so the two agree also when `Parent` is put with the other components of a new entity, put later, replaced or removed, and when the child is removed. A game cannot write `Children`: its list is not public, and it has no way to make one.

The operations with the check of criterion 4 are `World::set_parent`, `World::remove_parent`, `Commands::set_parent` and `Commands::remove_parent`. They join the lists of [REQ-CORE-008](REQ-CORE-008.md) and [REQ-CORE-009](REQ-CORE-009.md). The error is `HierarchyError`. Commands cannot give an error back, so they write it to the log.

For criterion 3, removing an entity removes every entity under it, with `World::despawn` and with `Commands::despawn`. Before, the entities under it stayed, with a `Parent` that named a dead entity.

Putting `Parent` as a component does not check for a cycle. [REQ-CORE-005](REQ-CORE-005.md) covers what happens then.

**Since issue #293.** Removing `Children` from an entity that still has children does not leave the two components in disagreement: the engine puts the list back.
