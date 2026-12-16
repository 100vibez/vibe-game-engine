# REQ-CORE-025: A game in the editor's Viewport restarts the scene of Play without starting again

| Field | Value |
|---|---|
| ID | REQ-CORE-025 |
| Area | Core |
| Priority | High |
| Status | Implemented |
| Source | Issue #923; ADR-0115, step 4; ADR-0120, "Step 4: Restart Scene" |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

A game made with `Game` that plays in the editor's Viewport SHALL, for each `ToGame::Restart` of the channel, before its next frame, remove the spawn of the scene of Play and spawn the scene of the message in its place, keeping its resources, the other scenes that it loaded and the entities that it made in code; and the editor SHALL refuse a game of version 5 of the channel.

## Rationale

A new Play costs the build, if any, the start of the program and its first picture: 0.76 to 1.04 s when nothing is to be built (ADR-0103). To try a level again from its start the game needs only the scene's own entities anew. The spawn of the scene of Play is what `Scenes::initial` names; removing it (`SceneSpawner::despawn`) leaves the entities of others in place, and spawning the scene again gives each entity its values of the scene: a body that physics moved, a door that the game opened and an entity that an edit added are as the scene has them. What the game keeps outside the scene, its score, its own entities, its loaded scenes, stays, as it stays when a game changes scenes (`Scenes::change_to`).

A game of version 5 of the channel cannot read `Restart`: it writes the line to its log as not a message, and the user sees nothing happen. Version 6 makes the editor refuse such a game, which Play builds anew.

## Acceptance criteria

1. After a restart, a body that physics moved is at its place of the scene, and physics moves it from there.
2. An entity that the game made in code, and a resource of the game, are there after a restart, unchanged.
3. The scene spawned is the scene of the message: an entity that it adds is there, one that it does not have is gone, and the spawn of the scene of Play has the entities of the message once.
4. A restart that comes before the game's first frame takes the place of the edits that came before it, and is done after that frame.
5. A scene that cannot be spawned leaves the world as it was, with a warning on the game's output.
6. The game writes to its output how long the restart took, from the removal of the spawn to the end of the new one.
7. `CHANNEL_VERSION` is 6 or later, and a hello of version 5 is refused with a message that says to build the game.

## Verification

Unit tests `req_core_025_*` in `crates/vibe-engine/src/editor_channel/restart_tests.rs`, with a `Game` and the loop's `Player`; `req_core_025_the_time_of_a_restart_is_measured` restarts the demo's Courtyard and prints the time. Criterion 6 by inspection of `Edits::restart_now` in `crates/vibe-engine/src/editor_channel/edits.rs`.

## Notes

The editor's side is REQ-EDITOR-268. An entity that the game made in code under an entity of the scene stays, under no parent, as `SceneSpawner::despawn` leaves it; a game that wants it gone removes it itself.
