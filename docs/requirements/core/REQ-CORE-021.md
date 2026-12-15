# REQ-CORE-021: A game in the editor's Viewport takes the edits of the scene before its next frame

| Field | Value |
|---|---|
| ID | REQ-CORE-021 |
| Area | Core |
| Priority | High |
| Status | Implemented |
| Source | Issue #920; ADR-0115, step 1; ADR-0120 |
| Crates | `vibe-engine` |

## Requirement

A game made with `Game` that plays in the editor's Viewport SHALL put each `ToGame::Edit` of the channel on its world before its next frame, value by value (REQ-SCENE-047), SHALL keep an edit that comes before its first frame until that frame has spawned its scene, and SHALL write what it cannot use to its output as a warning, an entity that it does not have once; the editor SHALL refuse a game of an earlier version of the channel.

## Rationale

A change of the scene in the editor reached the running game only through a new Play, after a build of seconds (ADR-0115, "Measurements of the build"). A message of the channel reaches the game in 0.02 ms, and the game's next frame shows it.

## Acceptance criteria

1. A changed field of a light is in the game's world after its next frame; its other fields are as before.
2. An edit that comes before the first frame is applied after it.
3. Each frame of a drag moves the entity to the place of that frame.
4. A body that physics moved keeps its place when an edit changes its colour, and goes on from there.
5. An unknown component is a warning on the game's output, and the rest of the edit applies; an entity that the game does not have is told once.
6. `Edit` is a line of JSON of the form of ADR-0120; a hello of an earlier version is refused with a message that says to build the game (version 4 since REQ-CORE-022, 5 since REQ-CORE-023).

## Verification

Unit tests `req_core_021_*` in `crates/vibe-engine/src/editor_channel/edit_tests.rs`, with a `Game` and the loop's `Player`.
