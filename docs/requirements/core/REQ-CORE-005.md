# REQ-CORE-005: Hierarchy traversal always terminates

| Field | Value |
|---|---|
| ID | REQ-CORE-005 |
| Area | Core runtime |
| Priority | High |
| Status | Verified |
| Source | Finding #14, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-core`, `vibe-engine` |

## Requirement

Every traversal of the entity hierarchy SHALL terminate for any contents of `Parent` and `Children`, including cyclic or dangling links. This covers transform propagation and the world-transform lookup used by render extraction.

## Rationale

`propagate_recursive` recurses through `Children` without a depth guard or visited set. A cyclic `Children` list overflows the stack and aborts the process. `world_transform` in `crates/vibe-engine/src/render/extraction.rs` follows `Parent` links in a loop with no guard, so a cyclic `Parent` chain hangs the frame.

## Acceptance criteria

1. A world containing a cyclic `Children` list completes transform propagation without a stack overflow or panic.
2. A world containing a cyclic `Parent` chain completes render extraction without hanging.
3. A `Children` entry that refers to a despawned entity is skipped.
4. The invalid link is reported through the log at most once per frame.

## Verification

Tests named `req_core_005_*`: in `crates/vibe-core/tests/hierarchy.rs` with a cycle of two parents and with a parent that does not exist; in `crates/vibe-core/src/systems/transform.rs` with a `Children` list that is made wrong by hand (criteria 1 and 3). Criterion 2 is the test `a_cycle_of_parents_does_not_hang_the_reading_of_the_world` in `crates/vibe-engine/src/render/extraction/tests.rs`. Criterion 4 is read in the code.

## Notes

REQ-CORE-004 prevents these states through the API; this requirement covers components edited directly.

**As built (issue #289).** The transform system computes each child once in a frame, and writes to the log once in a frame when a child is reached a second time. The code that reads the world for the renderer cuts a chain of parents where it comes back to an entity it passed, and writes that to the log once in a run of the program, which is within criterion 4. Since REQ-CORE-004, a `Children` list cannot be written from outside the engine, so a cycle in it comes only with a cycle of `Parent`; the entities of such a cycle are under no root, and the transform system does not reach them.

**Since issue #293.** The code that reads the world for the renderer does not walk the hierarchy any more ([REQ-CORE-016](REQ-CORE-016.md)); it reads `GlobalTransform`. The transform system now starts from the entities that changed, so it reaches the entities of a cycle of `Parent` too. It computes each once in a run and writes the cycle to the log once in a run. The test of criterion 2 computes the world transforms of such a world and then reads it for the renderer.
