# REQ-SCENE-028: A runtime scene gives the same world as its text scene

| Field | Value |
|---|---|
| ID | REQ-SCENE-028 |
| Area | Scene |
| Priority | High |
| Status | Proposed |
| Source | Issue #444; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene`, `vibe-engine` |

## Requirement

Loading a runtime scene SHALL give the same world as spawning the text scene that it was built from.

## Rationale

Two ways to load a scene exist after this step. A game is made with text scenes and shipped with runtime scenes. If the two differ, a defect shows only in the shipped game. ADR-0011 asks for a test that loads the same scene both ways and compares the worlds.

## Acceptance criteria

1. A function spawns a runtime scene into a world and returns a handle. REQ-SCENE-023 holds for it: the entities carry the handle, are found by id, and are removed by it.
2. For the same scene, both ways give the same entities: the same ids, names, tags, transforms bit for bit, parents, and order of children.
3. For the same scene, each entity has the same components both ways. Two components are the same when they are written as the same text.
4. The settings of a scene are read the same both ways.
5. A runtime scene is spawned as an instance from code (REQ-SCENE-024), any number of times, with the same ids as the text scene gives.
6. A component that the build step gave a warning for is missing both ways.
7. The comparison runs on every scene file of the repository and on test scenes with instances inside instances, changes, references, a hierarchy, tags and entities that are not enabled.

## Verification

Tests named `req_scene_028_*`: one function compares two worlds by criteria 2 to 4 and is used for every scene of criterion 7. A test changes one value in a built scene and sees the comparison fail, so that the comparison itself is tested.

## Notes

Components of a type that cannot be written as text are compared by a function that the test gives.

The time to load a scene both ways is measured once, with a stated scene, and the numbers are written in the pull request. This requirement sets no limit: the limits are set from measurements of this engine.
