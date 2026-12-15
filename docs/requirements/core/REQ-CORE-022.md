# REQ-CORE-022: A game in the editor's Viewport adds and removes the entities of the edits of the scene

| Field | Value |
|---|---|
| ID | REQ-CORE-022 |
| Area | Core |
| Priority | High |
| Status | Implemented |
| Source | Issue #921; ADR-0115, step 2; ADR-0120 |
| Crates | `vibe-engine` |

## Requirement

A game made with `Game` that plays in the editor's Viewport SHALL, for each `ToGame::Edit` of the channel, before its next frame, remove the entities of its `removed` with everything under them and spawn the entities of its `added` into the spawn of the scene of Play (REQ-SCENE-048), and the editor SHALL refuse a game of version 3 of the channel.

## Rationale

A game of version 3 of the channel (step 1 of ADR-0115) reads an edit with `added` and `removed` without a word and leaves them out, while the editor no longer says that they reach the game only at the next Play. Version 4 makes the editor refuse such a game, with a message that says to build it; Play builds the game with the engine of the editor, so this happens only with a game built before.

The spawn of the scene of Play is the spawn of the scene that was given to `Game` (`Scenes::initial`). An added entity is part of it, so that a game that changes to another scene (`Scenes::change_to`) removes it with the rest of the scene of Play. When the game has removed that scene, an added entity is a warning.

## Acceptance criteria

1. An entity added in the editor is in the game's world after its next frame, with its components and place, in the spawn of the scene of Play.
2. A deleted entity is gone, and physics goes on without its body; Undo of an add removes the entity again.
3. A disabled entity is removed, and enabled again it is back with the values of the scene.
4. A child of a removed parent goes with it, and so does an entity that the game made under it.
5. An added instance brings the entities that it puts in, by their derived ids, each under its parent.
6. `CHANNEL_VERSION` is 4 or later (5 since REQ-CORE-023, 6 since REQ-CORE-025), and a hello of version 3 is refused with a message that says to build the game.

## Verification

Unit tests `req_core_022_*` in `crates/vibe-engine/src/editor_channel/add_remove_tests.rs` and `edit_tests.rs`, with a `Game` and the loop's `Player`.
