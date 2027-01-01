# REQ-SCENE-045: A game changes to another scene without stopping a frame

| Field | Value |
|---|---|
| ID | REQ-SCENE-045 |
| Area | Scene |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #695; REQ-SCENE-044 left it open; criteria 3, 4, 8 and 10 amended by ADR-0166 (issue #909), criterion 4 again by its amendment of 2026-12-22 (issue #1259) and by ADR-0172 (issue #1292) |
| Crates | `vibe-engine` |

## Requirement

When a game asks for it, the engine SHALL load the scene of a change in the background, SHALL keep the scenes that are loaded whole meanwhile, and SHALL remove them in the frame in which the last unit of the new scene appears.

## Rationale

`Scenes::change_to` reads the new scene and spawns it whole in one frame, which a large level makes long (REQ-SCENE-025). `Scenes::load_in_background` loads a scene over some frames, next to the scenes that are there (REQ-SCENE-044). It is not a change: a game that wants the next level without a stop has to remove the old scenes itself, and nothing says what a frame between the two has.

The maintainer chose the rule on 2026-12-14: the new scene loads in the background while the old scenes stay whole, and they leave in the frame in which the last unit of the new scene appears.

## Acceptance criteria

1. A system asks for a change to a scene in the background. The request has the states of REQ-SCENE-044: loading, loaded with the spawn, or failed with the error.
2. The new scene is loaded as REQ-SCENE-044 loads a scene: it is read off the main thread while frames go on, and its units are put into the running world within the budget of each frame.
3. Until the handover of criterion 4, every scene that is loaded stays whole and loaded. The units of the new scene that have appeared are in the world next to it, inactive and marked `Staged`, and their ids are not in the `EntityIdMap` of the world. An independent gradual removal continues under REQ-SCENE-054.
4. Once the last unit of the new scene is in and, from the next frame on, no entity of it has the mark `WaitingForAssets` of REQ-ASSET-007, its roots are turned on (REQ-CORE-028), which takes effect at the next frame boundary. In `Input` of the frame after that, before the systems of the game run, the scenes of criterion 5 are removed, the ids of the new scene enter the `EntityIdMap`, and the settings of the new scene become resources. The request is loaded, and the picture shows the new scene, only when the renderer has the copies of its assets and the shaders that its frame needs, for at most 10 seconds, and has then measured its indirect light at each probe as often as the scene asks (`SceneBouncedLight::rounds_before_picture`, 40 by default), for at most 2 seconds. Until then the picture of the old scene stays, no time passes in the new one, menus are drawn and answer, and no frame waits. The `Staged` marks are removed when the request is loaded. The first scene of a game is shown under the same conditions, behind an empty picture. Without a renderer that is the frame of the handover. An asset that failed does not hold the change. So no system that leaves `Staged` entities alone sees the new scene next to an old one, and none sees a frame that has neither.
5. The scenes that are removed are those that were asked for before the change: a scene that is loaded, and a scene that was asked for in the background. Handover also clears the remaining units of earlier scenes undergoing gradual removal. What the game made in code stays, and an open world stays.
6. A scene that is asked for after the change stays, also when it is loaded before the change is done. Of two changes that load at once, the one that was asked for last is the scene at the end.
7. A change that fails removes nothing. It fails as a scene of REQ-SCENE-044 fails (its criterion 9): the units that appeared are removed, and the scenes that were loaded are whole and loaded. Independent removals continue. A background change to the entry being removed fails before starting a read (REQ-SCENE-054).
8. The new scene may have the ids of the scenes that its handover removes, so a level can be loaded again over itself. An id that would still be in the world after the handover (an entity made in code, a scene asked for after the change, an open world) fails the change at its handover, and criterion 7 holds.
9. A request to remove a change that is loading drops it: its units that appeared are removed, and the scenes that were loaded stay.
10. A scene from text or from a document, and every scene of a game without a pack, is read and built on the thread too: no source of a change in the background is read in a frame.
11. `Scenes::change_to` and `Scenes::load_in_background` are as REQ-SCENE-025 and REQ-SCENE-044 have them.

## Verification

Tests named `req_scene_045_*` in `vibe-engine`, with a `vibe_core::App`, no window, and a reader of the pack behind a gate that the test opens, as the tests of REQ-SCENE-044 have: the entities in the world after each frame with a budget of zero, with the scene that was there; a system of the game that notes in every frame whether the old scene is there and how much of the new one; scenes that were asked for before and after the change, with an open world; two changes at once; a scene that the pack does not have, a unit that cannot be spawned, and a scene with an id of the loaded scene; a change that is removed while it loads; a scene from a document, with and without a pack; and a load in the background that is not a change, next to a loaded scene.

### As built (issue #695)

**The request** is `Scenes::change_to_in_background(scene)`. It gives a `SceneRequest`. Its state is `SceneState::Loading` until the frame in which the last unit appears, and then `SceneState::Loaded` with the `SceneHandle`. There is no new state.

**Loading** is that of REQ-SCENE-044, with nothing of its own: the same thread, the same units, the same budget, and the same place among the parts of worlds in a frame.

**The frame of the change.** When the last unit of the new scene is in the running world, in the phase `Input`: every loaded scene with an older request is removed, then the settings of the new scene (`AmbientLight`, `FogSettings`) become resources, and the request is loaded. The last unit is put first, so a unit that cannot be spawned fails the change before anything is removed.

**Which scenes leave** is told by the order of the requests, which a `SceneRequest` carries. An older request is removed, and a later one stays. `Scenes::change_to` has the same rule in another form: it removes what is loaded when the engine comes to it, and the requests of a frame are done in their order.

**A scene that was asked for in the background before the change** is loaded when the change is done, and is removed as a loaded scene. The thread reads scenes in the order of their requests, and their units are put in that order, so an older scene is never on its way still.

**The resources that a removed scene set** go: a setting that the new scene has takes their place, and one that it does not have goes back to what the program had set (REQ-SCENE-025, criterion 8; since issue #1421).

**Dropping.** `Scenes::remove` of the request, and a `Scenes::change_to` that is asked for while it loads, drop it as they drop a scene of REQ-SCENE-044.

**Limits.**

- While the change loads, the old scenes and a part of the new one are in the running world together. The systems of the game and of the engine act on all of these entities. A game that goes from one level to another in the same place can change to a small scene first, with `Scenes::change_to`, and then to the level in the background.
- The new scene cannot have an id of a loaded scene (criterion 8). So a level is not loaded again over itself in the background. The failure is found when the unit with that id is reached, after the units before it appeared.
- Both scenes are in memory until the frame of the change.
- Handover removes the remaining units of old scenes in one frame.
- The limits of REQ-SCENE-044 hold: a unit is not divided, and the scenes come after the cells of open worlds in a frame.
- No time was measured.

**Between the handover and the first picture** (issue #1259) the new scene is in the world, on and still marked `Staged`. It gets no keyboard, mouse, touch or gamepad, its sounds wait, and its menus and texts on the screen are neither drawn nor pressed. `Update` runs with a time of zero, and `FixedStep` does not run. `Scenes::remove`, another change and Quit act on it as on a loaded scene; the old scenes are gone, so a removal leaves none. `Scenes::has_taken_over` tells a game that the handover is done. What a system spawns meanwhile is seen and heard unless it has the mark `Staged` of the request. The tests are in `crates/vibe-engine/src/open_worlds/holding/tests.rs`, and those of the picture in `crates/vibe-engine/src/render/state/kept_picture/tests.rs`.

**The shaders** of the new scene are made in the same time, on other threads (issue #1292, ADR-0172). The passes of the frame say what they still have to make, and do not run until it is there. The first ten frames that are seen make no pipeline of a pass, also with thin glass, fog and probes. The frame that begins to keep the old picture makes none either (issue #1311): the pipeline that copies it is made with the first scene of the game. What a script or a changed file brings later is made in its frame, and the log names it once. Before the first picture of a game no time passes either; its sounds and menus are not held, since its scene has no request. The tests are in `crates/vibe-engine/src/render/state/shader_making/tests.rs`.

Tests: `crates/vibe-engine/tests/scene_change_in_background.rs`, with the scene and the helpers of `crates/vibe-engine/tests/town_pack/camp.rs`.

## Notes

The other rule that was looked at: to remove the old scenes when the new scene has been read, and to put its units after that. No frame then has two scenes, and a level can be loaded again over itself. But the game then has frames with neither scene whole, and needs something of its own to show in them.

Entities of a change that is loading are inactive and marked `Staged` (ADR-0166), so the systems of a game do not move them, and a game that queries without the `Active` filter can leave them out with `Without<Staged>`. A scene loaded beside others with `Scenes::load_in_background` still appears unit by unit, as REQ-SCENE-044 has it.
