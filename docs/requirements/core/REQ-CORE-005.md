# REQ-CORE-005: Hierarchy traversal always terminates

| Field | Value |
|---|---|
| ID | REQ-CORE-005 |
| Area | Core runtime |
| Priority | High |
| Status | Proposed |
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

Unit tests building a two-entity cycle and a dangling child, then running `propagate_transforms` and the render extraction functions.

## Notes

REQ-CORE-004 prevents these states through the API; this requirement covers components edited directly.
