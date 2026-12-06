# REQ-SCENE-021: A scene that contains itself is refused

| Field | Value |
|---|---|
| ID | REQ-SCENE-021 |
| Area | Scene |
| Priority | High |
| Status | Proposed |
| Source | Issue #244; step 1 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

The engine SHALL NOT spawn a scene that is, directly or through other scenes, an instance inside itself.

## Rationale

A scene that names itself as the source of an instance never ends. Without a check, the engine reads files until the memory is full or the stack overflows, and the author gets no name of the file that is wrong.

## Acceptance criteria

1. A scene with an instance of itself is not spawned. The world has no new entity.
2. A scene A with an instance of B, where B has an instance of A, is not spawned. The same holds for a longer chain.
3. The error names the scenes of the chain, in order.
4. A scene with two instances of the same source, and a scene whose two sources both have an instance of a third, are spawned: using a scene twice is not a cycle.
5. The check ends for any input, and does not depend on a limit of depth.

## Verification

Tests named `req_scene_021_*` in `vibe-scene`, with sources given from memory: a scene in itself, a chain of two and of three, and the two cases of criterion 4.

## Notes

Two paths that name the same file in different ways (`a/../b.scene.json`) are the same scene for this check.
