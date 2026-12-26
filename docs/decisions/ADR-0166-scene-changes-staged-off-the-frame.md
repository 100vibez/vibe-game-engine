# ADR-0166: Scene changes read off the frame and staged inactive until one handover

| Field | Value |
|---|---|
| Status | Accepted with the merge of #1234 on 2026-12-21 |
| Superseded in part | By [ADR-0184](ADR-0184-bounced-light-changes-in-small-steps.md): 15 rounds before the picture of a scene, in decision 3 of the amendment of 2026-12-22 |
| Date | 2026-12-21 |
| Serves | Issue #909, [REQ-DEMO-005](../requirements/demo/REQ-DEMO-005.md) criteria 1 to 3, [REQ-DEMO-004](../requirements/demo/REQ-DEMO-004.md) criterion 2; amends [REQ-SCENE-045](../requirements/scene/REQ-SCENE-045.md) criteria 3, 8 and 10. Builds on [ADR-0157](ADR-0157-runtime-activation.md) (runtime activation, REQ-CORE-028) and REQ-ASSET-007 (the mark of an entity whose assets are loading) |

## Context

REQ-DEMO-005 asks that every change of scene in the demo (Start, each exit, Restart level,
Main menu) loads while the window keeps drawing, that the frame thread never waits for a read
of the destination, that no partial destination is drawn or plays, and that the destination is
handed over once, complete, with its first playable picture holding every essential asset
(the G2 ruling of 21 December 2026). Restart must restore the level with the same ids.

`Scenes::change_to_in_background` (REQ-SCENE-045, issue #695) meets this only in part:

- It reads on the thread "vibe-worlds" only a scene with a path in a game with a pack of
  scenes. A text scene, a `SceneSource::Document` and every scene of a game without a pack are
  read, checked and spawned in one frame (criterion 10). The demo runs from `demo/project`
  without packs, and an override from `VIBE_START_SCENE` is a document even in a packed game.
- The units of the destination appear in the live world next to the old scene as they are put
  (criterion 3): rendering, physics and game systems see a partial destination.
- A destination with the id of a live entity fails (criterion 8), so Restart, which loads the
  same ids, cannot use it.
- Nothing waits for the assets of the destination: a mesh or texture still loading when the
  last unit appears is drawn later.

## Decision

1. **Every source is read off the frame.** A background load or change of a
   `SceneSource::File` without a pack, a `Document` and an `Embedded` scene is sent to the same
   reader thread as a packed scene. There the text is read through the game's `AssetReader`
   (so a test can hold it), parsed, its instance sources read, and
   `RuntimeScene::build` makes the runtime scene, which is checked and divided into units as a
   packed scene is. `ComponentRegistry` becomes `Clone`, its entries shared behind `Arc`; the
   reader gets a copy taken in the frame of the request, so components registered later do not
   reach a read already under way. The frame thread only sends the job and collects the result.
2. **The destination is staged inactive.** Each unit of a change is spawned within the frame
   budget as today, but locally off from its first frame (REQ-CORE-028, criterion 1, initial
   state) and marked `Staged(request)`. An inactive branch supplies no picture, light, body,
   sensor or sound, so the old scene plays and draws alone. Game queries that are not filtered
   by activity still see staged entities (REQ-CORE-028, criterion 2); a game that runs systems
   during a change filters them out (`Without<Staged>`), and the demo runs no gameplay while a
   change is pending.
3. **Ids of a staged scene are not live until handover.** The units of a change register their
   ids in a map of their own request, not in `EntityIdMap`. A parent or entity reference is
   resolved in that map first. The check against live ids leaves out the ids of the scenes that
   the change will remove, so Restart and a title that shares the ids of a level are accepted.
   An id that would still clash after the removal (an entity made in code, a scene asked for
   after the change, an open world) fails the change as criterion 8 says.
4. **Handover waits for the essential assets, then takes two frame boundaries.** After its
   last unit is put, a change is `Loading` until no staged entity has the mark
   `WaitingForAssets` of REQ-ASSET-007. Marks are set after `Input`, so this is checked from
   the next frame on. The parts that may arrive later are the cells of an open world, which
   stream as before and are not part of the scene. An asset that failed does not hold the
   change: REQ-ASSET-007 does not count it as waiting, its store keeps the reason, and the
   scene plays without it, as after `Scenes::load`. Then, in `Input` of frame N, the staged roots are asked to be on
   (`World::set_active`), which takes effect at the boundary before the next `Input`
   (REQ-CORE-028, criterion 1). In `Input` of frame N + 1, before the systems of the game: the
   clash of ids is checked again, for what came in between, and a clash fails the change before
   anything is removed; then the changes asked for earlier that are still on their way are
   dropped, the old scenes are removed, the staged ids enter `EntityIdMap`, the `Staged` marks
   are removed, the settings of the scene become resources, and the request is `Loaded`. Frame
   N draws and simulates the old scene alone; frame N + 1 the new one alone. A clash of ids
   with what survives the change is checked in frame N too, before anything is turned on.
5. **Cancellation and failure.** `Scenes::remove` of a pending change, a later change that is
   handed over first, or a failed read drops it: staged entities are despawned, its id map is discarded, and a result
   that the reader sends later for it is ignored. The read itself is not interrupted; the reader
   thread drops the result. Quit does not wait for the reader.
6. **Test and measurement hooks.** Tests hold a read behind a gate by giving the game an
   `AssetReader` that blocks on a barrier with a timeout, and delay one asset by its path. The
   engine records, when `FrameTrace` is a resource, monotonic nanoseconds at frame entry and
   immediately before and after the window `queue.present` in
   `crates/vibe-engine/src/render/setup.rs`, with the frame number, the wait for the surface of
   the window, the view and projection of the camera before the jitter of temporal
   antialiasing, and the scene events of the frame (request, read, last unit, assets ready,
   handover). The interval between pictures is taken between pictures whose matrices differ. The buffer is kept in memory and
   written by the game after the run (REQ-DEMO-005, criterion 4 protocol).

`Scenes::change_to` and `Scenes::load` keep their one-frame behaviour (REQ-SCENE-025).
`Scenes::load_in_background` gains decision 1 but not 2 to 4: a scene loaded beside others
still appears unit by unit, as REQ-SCENE-044 has it.

## Amendment of 2026-12-22: the scene is shown when its picture is ready (issue #1259)

After the handover the renderer still had to copy the meshes and textures of the scene to the
GPU and to measure its indirect light. The player saw both: objects appeared, and the light
settled over seconds. In the demo the first picture of a level differed from its settled
picture by 31 to 46 % of its brightness, summed over 576 blocks of the picture.

1. **The handover stays as it is; what follows it is hidden.** From the frame in which
   the last unit is put until frame N (decision 4) the renderer keeps the picture of each frame,
   so a frame that the window does not take leaves the one before it. From frame N + 1 it draws the new scene as always, covers it with
   the kept picture, and draws the menus over that. No pass is left out, so no pipeline or copy
   is new in the first frame that is seen. (Since
   [ADR-0172](ADR-0172-shaders-of-a-scene-made-before-it-is-shown.md) the passes start when
   other threads have made their shaders.) The kept picture is one texture of the size of the
   window. It is freed with the first picture of the new scene, and a resize stretches it. The
   pipeline that copies it is made once, with the shaders of the first scene of the game
   (issue #1311).
2. **Two limits.** The scene waits at most 10 s for the copies of its assets, since a missing
   one is seen to appear, and then at most 2 s for its light. When the first limit ends the
   wait, the log names what is missing. Both run on the clock of the computer, so a window that
   cannot draw does not hold a change for ever. An asset that failed is not waited for.
3. **The light is measured once, when the copies are there.** The probes would otherwise
   measure the scene as it arrives and begin anew (ADR-0140). While nobody sees the scene, a
   frame measures up to 12288 probes in place of 1024, and takes copies for up to 8 ms: only
   the menus have to answer, so such a frame may take longer, up to about 50 ms in single
   frames on an Apple M5. The scene says how often each probe is measured, 40 times by default
   (`SceneBouncedLight::rounds_before_picture`, ADR-0184). Probes that rest, and a scene
   without probes, end the wait at once. The exposure adapts at once in these frames.
4. **Nothing happens in a scene that nobody sees.** The clock of the world is held
   (`vibe_core::hold_time`), so no fixed step runs and `Time::delta` is zero. After the menus
   took their input the rest of it is taken from the game. The sounds of the scene wait
   (`SoundWaits`), and its menus and texts are left out by their mark `Staged`, which now stays
   until the scene is shown. Systems of `Update` do run, with a delta of zero, so that a level
   can set itself up. What they spawn is seen and heard at once, unless they give it the mark
   `Staged` of the request. A game that makes the camera of a scene itself makes it as soon as
   `Scenes::has_taken_over` is true, so that the scene is prepared for that view.
5. **The request is `Loading` until then**, so a game that waits for `Loaded` starts with the
   first picture. The old scenes are gone from the handover on: a change that is removed after
   it leaves no scene. A recording whose game declares the change as a load until the request is
   loaded, as the demo does, plays the same as before: the frames of a load are no steps of it.
   In a recording without declared loads the length of a change is not fixed, as before.
   `FrameTrace` has the handover as before, and the new event `Shown`.
6. **Without a renderer** a change is loaded at its handover, as before.

A change takes longer by what the player saw settle before. In the demo, from the request to
the first picture, on a computer with Linux and a release build at 640 by 360 and 60 frames per
second: Courtyard 0.10 s before and 0.52 s after, Tower 0.08 s and 0.23 s, Archive 0.10 s and
0.52 s. The parts in the Courtyard: 0.14 s of copies, 0.16 s until the rays have the scene and
the first rounds are measured, 0.09 s for the other rounds. The first picture then differs from
the settled one by 1.6, 1.4 and 4.6 %.

Not taken: to cover the change with a picture of the game's own, which each game would have to
time by itself; and to ask for the copies while the scene is staged, which would shorten the
wait by the time of the copies (0.01 to 0.14 s here) and make the renderer read entities that
are off.

## Requirement changes this record asks for at G3

- REQ-SCENE-045 criterion 3: the units of a change are in the world inactive and marked
  `Staged` until handover; only a load (`load_in_background`) appears unit by unit.
- REQ-SCENE-045 criterion 8: a change may carry the ids of the scenes it replaces; it fails only
  for ids that survive its handover.
- REQ-SCENE-045 criterion 10: no source is read in the frame for a background load or change; a
  scene without a pack is read and built on the reader thread.
- REQ-SCENE-045 criterion 4 gains the wait for essential assets and the activation at the
  boundary between the two frames of the handover (decision 4).
- REQ-SCENE-044 criterion 11: a background load of a scene without a pack is read on the
  thread as well (decision 1), so it is loading for some frames and not loaded in one.

## Options not taken

- **A second world for the destination, moved over at handover.** It isolates the destination
  completely, also from unfiltered game queries. But the ECS library cannot move an entity with
  all of its components between worlds without a clone function for each component type, and
  moving a whole level in one frame is the long frame this work removes.
- **Keep the decoded units and spawn them all at handover.** No staging is needed, but spawning
  a level of several hundred entities with their meshes, colliders and probes in one frame is
  again a long frame, and assets could only start loading at handover.
- **Hide the destination by moving it far away or by layer masks.** Physics, lights, probes
  and sounds would still act; every subsystem would need its own exception.
- **Read text scenes on a thread but build and check them on the frame thread.** Building a
  runtime scene from text spawns it once into a scratch world; for the Courtyard that is most of
  the cost of a load.
- **A requirement that the demo ships packs only.** The override from `VIBE_START_SCENE` and
  the editor's Play are documents; the demo must change scenes in both.

## Consequences

- A change is never shorter than its read plus one frame, and holds the old scene for as long
  as the destination takes; memory peaks at both scenes, the new one inactive.
- Systems that a game runs during a change must leave `Staged` entities alone; existing
  unfiltered queries see them. The demo freezes its gameplay instead.
- `ComponentRegistry` is cloned once per background request.
- The reader thread is one: a slow read delays the next one. Cells of open worlds share it.
- Every asset of the scene is essential: a slow far asset delays the handover. A level that
  wants parts to stream puts them in cells of an open world.
- A change that is drawn takes longer, by the copies and the light of its scene (amendment
  of 2026-12-22).
- The handover takes one frame more than a handover without activation.
- Restart and the title share ids with the level they replace, which was refused before.
