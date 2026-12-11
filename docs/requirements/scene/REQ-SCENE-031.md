# REQ-SCENE-031: A game loads its scenes from a pack by the same names

| Field | Value |
|---|---|
| ID | REQ-SCENE-031 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #444; step 2 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

A game that is given a pack of runtime scenes SHALL load every scene from it, by the names that it uses for text scenes.

## Rationale

A game names its first scene and asks for others by path (REQ-SCENE-025). If a shipped game had to name its scenes in another way, the code of the game would differ between development and shipping, and the difference would be tested only at the end.

## Acceptance criteria

1. A game is given a pack by a setting. Its first scene and every scene that it asks for through `Scenes` are then read from the pack.
2. A game without that setting reads text scenes as today. No other code of the game changes between the two.
3. A name that the pack does not have makes the request fail, with an error that names the scene and the pack. The text file is not read in its place.
4. A pack that is refused (REQ-SCENE-029) makes the request fail in the same way, and the first scene gives the error of REQ-SCENE-002.
5. The pack can be given as a file and as bytes in memory, so that a game on the web can carry it.
6. The requests keep their order and their point in the frame (REQ-SCENE-025).

## Verification

Tests named `req_scene_031_*` in `vibe-engine`: the tests of REQ-SCENE-025 run a second time with a pack that the test builds first; a name that is missing; a pack with another stamp.

## Notes

Reading and decoding a scene off the main thread, within a budget for each frame, is step 3.

Which pack a game is given, and how a shipped game finds it beside the program, is not set here.
