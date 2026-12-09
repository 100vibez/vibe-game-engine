# REQ-SCENE-025: A running game loads, removes and changes scenes

| Field | Value |
|---|---|
| ID | REQ-SCENE-025 |
| Area | Scene |
| Priority | High |
| Status | Proposed |
| Source | Issue #244; step 1 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-engine` |

## Requirement

A system of a game SHALL be able to ask for a scene to be loaded and for a loaded scene to be removed, and SHALL be able to read what became of each request.

## Rationale

`Game` loads one scene, before the first frame, and has no function to change to another. A game with a menu and two levels cannot be made from scenes. The only report of a failed load is the resource `InitialSceneError`, which knows one scene.

## Acceptance criteria

1. A system asks for a scene from a file, from text or from a document. The entities exist before the systems of the next frame run.
2. A system asks for a loaded scene to be removed. Its entities are gone before the systems of the next frame run.
3. A system asks to change to a scene: every loaded scene is removed and the new one is loaded, in the same step between two frames. No frame sees both, and no frame sees neither.
4. An entity that the game made in code stays through all three.
5. Each request has a state that a system reads: waiting, loaded, or failed with the error. A failed load is written to the log once, and leaves the world as it was.
6. The initial scene of `Game` is the first such request. REQ-SCENE-002 and REQ-SCENE-008 hold for it as before.
7. The component types that the game registered are used for every scene (REQ-SCENE-006).

## Verification

Tests named `req_scene_025_*` in `crates/vibe-engine/tests/`, on a `Game` turned into an app and updated frame by frame, with systems that count the entities they see.

## Notes

`InitialSceneError` goes away with this, or stays as a view of the state of the first request; the pull request says which.

The phases of a frame are fixed (REQ-CORE-010), and none of them is a step between two frames. The step is therefore a system of the engine in the phase `Input`, after `StartOfFrame`: it runs before `FixedStep` and `Update`, where the systems of the game are.

A load is read and spawned whole in one frame. Loading without stopping the frame is step 3 of ADR-0011, and the states of criterion 5 leave room for it.

A scene that stays through a change of scene (a player, a user interface) is not part of this requirement. A game keeps such entities by making them in code, or removes scenes one by one and not with a change.
