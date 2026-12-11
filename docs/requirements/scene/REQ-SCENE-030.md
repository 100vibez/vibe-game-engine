# REQ-SCENE-030: The build step builds again only what changed

| Field | Value |
|---|---|
| ID | REQ-SCENE-030 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #444; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene` |

## Requirement

The build step SHALL build a runtime scene again only when something that it is made from has changed, and the result SHALL be the same as a build from nothing.

## Rationale

A game with many scenes is built many times a day. Building every scene each time makes the step slow, and a slow step is skipped. A build that keeps too much is worse: it shows an old world, and nobody sees why. ADR-0011 asks the requirement to say how that is tested.

## Acceptance criteria

1. A second build with nothing changed builds no scene and leaves the pack with the same bytes. The build step returns, for each scene, whether it was built or kept.
2. A scene is built again when any of these changed: its text, the text of a source that it uses directly or through other scenes, the stamp of its component types (REQ-SCENE-029), or the version of the build step.
3. A scene is kept when only a scene that it does not use changed.
4. A change is a change of content. A file with a new time and the same bytes is not a change.
5. After any sequence of changes and builds, the pack has the same bytes as a build from nothing of the same inputs.
6. A scene that is no longer in the list of names is no longer in the pack.
7. A setting of the build step builds every scene.
8. What the build step keeps between two builds is in one folder that can be deleted. Deleting it costs time and changes no result.

## Verification

Tests named `req_scene_030_*`: for each cause of criterion 2 a test changes that one thing and reads which scenes were built; a test for criteria 3 and 4; a test that makes a list of changes, builds after each, and compares the bytes with a build from nothing (criterion 5).

## Notes

Criterion 5 is the test of a wrong cache: whatever is kept, the bytes have to be those of a full build.

Assets that a scene names are not inputs of the scene: the runtime scene has their names, not their data (REQ-SCENE-026).
