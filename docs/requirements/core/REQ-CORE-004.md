# REQ-CORE-004: Parent and child links stay consistent

| Field | Value |
|---|---|
| ID | REQ-CORE-004 |
| Area | Core runtime |
| Priority | High |
| Status | Proposed |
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

Unit tests on the hierarchy commands covering set, change, remove, despawn and the cycle case.
