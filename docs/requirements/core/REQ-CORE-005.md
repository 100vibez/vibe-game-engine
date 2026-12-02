# REQ-CORE-005: Hierarchy traversal cannot overflow the stack

| Field | Value |
|---|---|
| ID | REQ-CORE-005 |
| Area | Core runtime |
| Priority | High |
| Status | Proposed |
| Source | Finding #14, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-core` |

## Requirement

Transform propagation SHALL terminate for any contents of `Parent` and `Children`, including cyclic or dangling links.

## Rationale

`propagate_recursive` recurses through `Children` without a depth guard or visited set. A cyclic `Children` list overflows the stack and aborts the process.

## Acceptance criteria

1. A world containing a cyclic `Children` list completes transform propagation without a stack overflow or panic.
2. A `Children` entry that refers to a despawned entity is skipped.
3. The invalid link is reported through the log at most once per frame.

## Verification

Unit tests building a two-entity cycle and a dangling child, then running `propagate_transforms`.

## Notes

REQ-CORE-004 prevents these states through the API; this requirement covers components edited directly.
