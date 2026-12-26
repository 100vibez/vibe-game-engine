# REQ-SCENE-025: A running game loads, removes and changes scenes

| Field | Value |
|---|---|
| ID | REQ-SCENE-025 |
| Area | Scene |
| Priority | High |
| Status | Implemented |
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
5. Each request reports waiting, loading, loaded, failed with the error, being removed or removed. Log a failed load once and leave the world as it was. A loaded packed scene can opt into gradual removal under REQ-SCENE-054.
6. The initial scene of `Game` is the first such request. REQ-SCENE-002 and REQ-SCENE-008 hold for it as before.
7. The component types that the game registered are used for every scene (REQ-SCENE-006).
8. A scene has the same settings (`AmbientLight`, `FogSettings` and the others of `SCENE_SETTINGS`) whichever scene came before it: two scenes in both orders give the settings that each gives alone. When a scene is loaded, each setting that it does not have, and that a scene set which is no longer loaded, goes back to what the program had set before, or is taken away when the program had set none, so that its default counts. It is so for a change, a change in the background, and a scene that is loaded after another was removed. The settings of a scene or an open world that stays are kept; a world that is closed in the same frame does not stay, and a scene does not from the frame in which it is asked to go gradually. Of several that have the same setting, the one loaded last is in force. When that one is removed or closed and another that stays has the setting, the value of that other comes back in the same step, as it was when it was replaced. Only when none that stays has it does the value stay until the next load of a scene or a world; a cell or a layer of a world is no load.

## Verification

Tests named `req_scene_025_*` in `crates/vibe-engine/tests/`, on a `Game` turned into an app and updated frame by frame, with systems that count the entities they see. That a failed load is written to the log once (criterion 5) is `req_scene_025_a_failed_load_is_written_to_the_log_once` in `crates/vibe-engine/tests/scene_requests.rs`, which collects the log of the test program. Criterion 8: the tests in `crates/vibe-engine/tests/scene_settings_order.rs` and, with a pack, open worlds and gradual removals, `scene_settings_packs.rs` beside it, and `req_scene_025_an_edit_without_the_setting_gives_back_what_the_program_set` in `crates/vibe-engine/src/scene_settings/tests.rs` for an edit in the editor's Play.

## Notes

`InitialSceneError` goes away with this, or stays as a view of the state of the first request; the pull request says which.

The phases of a frame are fixed (REQ-CORE-010), and none of them is a step between two frames. The step is therefore a system of the engine in the phase `Input`, after `StartOfFrame`: it runs before `FixedStep` and `Update`, where the systems of the game are.

### As built (issue #415)

The resource is `Scenes`, with `load`, `change_to`, `remove`, `state`, `initial` and `loaded`. A request is a `SceneRequest`, and its state is a `SceneState`: `Waiting`, `Loaded` with the `SceneHandle` of REQ-SCENE-023, `Failed` with the error, or `Removed`. The sources are those of `Game`: `SceneSource::File`, `Embedded` (text) and `Document`. See REQ-SCENE-054 for `remove_gradually` and `Removing`.

One system of the engine does the requests, in the phase `Input`, in the order in which they were made. It runs after the systems that write what the window reported (the new group `WindowInput` of `vibe-core`: the size of the window, keyboard, mouse and touch), and so after `StartOfFrame`. The group gives the step a stated order against those systems, which REQ-CORE-011 asks for. It also runs once before the startup systems, for the scene of `Game`, so REQ-SCENE-008 holds as before.

**A change** reads the new scene and checks it (REQ-SCENE-001) first. Only then does it remove the loaded scenes and spawn the new one. So a change to a scene that cannot be read or is not valid removes nothing (criterion 5). One failure is left that comes after the removal: the new scene has the id of an entity that is in the world and is not of a loaded scene. Then the old scenes are gone and the request is failed.

**"Every loaded scene"** is every scene that was loaded through `Scenes`. A scene that the game spawned itself with `SceneSpawner` stays, as an entity made in code does.

**`InitialSceneError` stays**, as a view of the state of the first request: it is inserted when that request fails, with the same error. Its field `error` is now an `Arc<SceneError>`, because the state holds the error too and a `SceneError` cannot be copied. The resource `InitialScene` is gone.

**What a removal leaves behind.** The resource `SceneDocument` is the document of the scene that was loaded last, also after that scene is removed. A setting that a removed scene set, and that no other scene or open world in the world has, stays until something is loaded, so that no default is seen between a removal and a load in a later frame (criterion 8, issue #1421). What a game writes into it in that time is lost at the load.

**What the program had set** (criterion 8) is the value that was in the world when a scene set a setting that no scene or world held. It is taken anew each time that happens. While the setting of a scene is in force, the value belongs to that scene: what a game writes into the resource then, such as fog that gets thicker, goes with the scene. A game that wants a value of its own for every scene sets it with `Game::resource`, or again after each change; a startup system runs after the first scene. The engine settles this once in a frame, after the requests for scenes and worlds, so their order in the frame does not matter.

`remove` of a request that is neither loading, loaded nor being removed writes a warning to the log and changes nothing. The states of all requests are kept while the program runs.

Tests: `crates/vibe-engine/tests/scene_requests.rs`. A new public function, `SceneDocument::validate`, gives the check of the spawner without spawning.

A load is read and spawned whole in one frame. Loading without stopping the frame is step 3 of ADR-0011, and the states of criterion 5 leave room for it. Since issue #686 it is a request of its own, `Scenes::load_in_background`, with the state `SceneState::Loading` (REQ-SCENE-044). `remove` and `change_to` drop a scene that is loading in that way. Nothing else of this requirement changed.

A scene that stays through a change of scene (a player, a user interface) is not part of this requirement. A game keeps such entities by making them in code, or removes scenes one by one and not with a change.
