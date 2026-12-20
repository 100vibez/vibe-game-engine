# REQ-DEMO-016: The Archive is made in the editor, stays dark until the power comes back, and is played by a recording

| Field | Value |
|---|---|
| ID | REQ-DEMO-016 |
| Area | Demo |
| Priority | High |
| Status | Proposed |
| Source | [Issue #911](https://github.com/100vibez/vibe-game-engine/issues/911), demo milestone M3 ([roadmap](https://github.com/100vibez/vibe-game-engine/blob/4f6e0145925a126aaeb467b7a7a78d69dbe3bf0b/devlog/roadmap/demo-game.md)) |
| Crates | `vibe-demo` |

## Requirement

The demo SHALL have a level, `Archive.vscene`, made in the editor. It leads from the Courtyard to the Tower, holds many lamps that cast shadows and that the lever lights one after another, and keeps pictures of fixed views before and after the power comes back. It SHALL be played from its entrance to its exit by a recording.

## Rationale

The [roadmap](https://github.com/100vibez/vibe-game-engine/blob/4f6e0145925a126aaeb467b7a7a78d69dbe3bf0b/devlog/roadmap/demo-game.md) describes the Archive as level 2: "indoors and dark". It shows "many point and spot lights and their shadows, indirect light, lights changed by the game, sounds in 3D". Issue #911 asks for:

- `Archive.vscene`, made in the editor: dark rooms of shelves and stone, the plates, the boxes and the lever, lamps that light up one after another along the rooms, and an exit to the Tower;
- the Room, which the Courtyard's exit leads to today, becoming the entrance of the Archive (proposed in the issue);
- content from the fetch script, at its size in metres, with its authors in `CREDITS.md`.

Issue #911 is done when:

- a recorded playthrough plays the level from its start to its exit;
- pictures before and after the power, from fixed views, are kept and compared, and looked at as a player sees them;
- the time of a frame with every lamp on is measured on the M5 by the clock.

What exists today:

- The Courtyard's exit changes to `Scenes/Room.vscene`, and the Room's exit leads back to the Courtyard.
- The Room has four point lights, a volume of probes and a reflection probe.
- `demo/game/tests/pictures.rs` keeps the views `courtyard` and `room`.
- The fetched content has worn wooden bookshelves, sandstone blocks, a power box, an industrial wall lamp and a hanging industrial lamp, and a loop of dungeon ambience for the Archive (`scripts/fetch_demo_content.json`).

A spot light takes one of the 24 shadow maps and a point light six, and the maps go to the lights nearest the camera (`docs/rendering/shadows.md`).

## Acceptance criteria

1. **Made in the editor.**
   - `demo/project/Content/Scenes/Archive.vscene` is made and saved in the editor. When the editor opens the saved scene again, it is the same scene.
   - Its entities are grouped as [REQ-DEMO-003](REQ-DEMO-003.md) asks, and the lists of its criteria 1 and 2 name the Archive and its pieces.
   - Its content is fetched by the fetch script, at its size in metres ([ADR-0041](../../decisions/ADR-0041-textures-at-their-size.md)), with its authors in `CREDITS.md`.
2. **The way through.**
   - The Courtyard's exit changes to the Archive.
   - The Archive begins in the room of the Room: the same room, in the Archive or as an instance of `Room.vscene`.
   - The Archive's exit changes to `Content/Scenes/Tower.vscene`, as [REQ-DEMO-011](REQ-DEMO-011.md), criterion 5, expects.
   - The exit can be reached only through a door that the lever powers ([REQ-DEMO-014](REQ-DEMO-014.md)).
   - Restart level and Main menu use the routes of REQ-DEMO-005 (proposed under #909), with no other change to them.
3. **The lamps.**
   - Past the lever there are at least two rooms.
   - Their lamps are point lights and spot lights, powered by the lever, and each casts shadows.
   - The level has more such lamps than the 24 shadow maps hold at once, so that the sharing of the maps by nearness is shown.
   - Along the route from the lever to the exit, no lamp lights before a lamp that is nearer the lever.
4. **Dark, then lit.**
   - Before the power, the rooms past the plates have only the light of lamps that the lever does not power, and of the outside.
   - In the kept picture before the power, and in the captures of criterion 5, the plates, the boxes and the lever can be seen.
   - After the last lamp lights, every room past the lever is lit by its powered lamps.
5. **Pictures.**
   - `demo/game/tests/pictures.rs` keeps two views of the Archive, each twice: before the power, and after the last lamp lights and the picture has settled ([REQ-RND-053](../rendering/REQ-RND-053.md)). One view looks along the rooms past the lever, and one at the plates and the lever. All four pictures are compared with the limits that the test already uses.
   - The same views are also looked at in the running game, before and after the power, with the project's render settings, captured with `VIBE_RENDER_CAPTURE_PATH` and `VIBE_RENDER_CAPTURE_FRAME` from the release build. The pull request records how each capture was made, how the power was brought on for it, and what was looked at.
6. **The recording.** A recording of input ([REQ-INPUT-013](../input/REQ-INPUT-013.md) to [REQ-INPUT-017](../input/REQ-INPUT-017.md)), played with the fixed step, plays the Archive from its entrance to its exit. It does these acts in this order, and the test checks each one at the fixed step where it happens:
   - it carries a box onto each plate, and both plates are pressed by boxes;
   - it passes the door of the plates;
   - it uses the lever, and the power comes on in that step;
   - each lamp lights in its step, in the order of REQ-DEMO-014;
   - the powered door opens, and the player enters the exit, which makes one request to change to the Tower.

   Each check is of a value that the test states: a position within a stated tolerance, or a state. Two runs in one process are compared step by step, and they are the same. A test fails when the file is not the recording of the level's acts.
7. **The time of a frame.**
   - It is measured on an Apple M5, in the release build with the project's render settings, at 2560 × 1440. Whole frames are measured by the clock, over 300 frames: their median, and the time that 99 of 100 frames stay under.
   - It is measured from each view of criterion 5, before the power and with every lamp on, after a warm-up.
   - The numbers, the build, the commit and the steps go into the notes of this file. No limit is set here.

## Verification

| Criterion | Test or check |
|---|---|
| 1 | `demo/game/tests/levels.rs`, as for the other levels, checks the Archive's groups, sizes and content. `python3 scripts/fetch_demo_content.py --check-credits` passes. The pull request records the editor's commands used, and a check that opens the saved scene in the editor again and compares it |
| 2 | `levels.rs` reads the exits of the Courtyard and of the Archive, and checks that every way from the entrance to the exit passes the powered door. The route tests of REQ-DEMO-005 cover Restart level and Main menu once the Archive exists |
| 3 | `levels.rs` counts the powered lamps of each kind that cast shadows, and the shadow maps that they need. It orders the lamps along the route by their delays |
| 4, 5 | `demo/game/tests/pictures.rs`, with the views `archive_rooms` and `archive_lever`, each before and after the power, run with a GPU on fetched content. The pull request records the captures from the running game and what was looked at |
| 6 | `demo/game/tests/playthrough.rs`, with `demo/game/tests/recordings/archive.json`, made from the acts as `courtyard.json` is, with the ordered checks of criterion 6 |
| 7 | Measured on the M5. The numbers go into the notes of this file |

## Notes

**The limit of the time.** Milestone M4 of the roadmap sets the limits of each level's time per frame, from what shipped engines reach on the same machines. Criterion 7 only measures. The time before the power also shows what the unlit lamps cost, which REQ-CORE-028 (proposed under #908), criterion 4, asks to be nothing.

**The Room.** Whether `Room.vscene` stays a scene of its own, placed in the Archive as an instance, or its content moves into `Archive.vscene`, is chosen by the pull request that makes the Archive. That pull request also changes what names the Room: the lists of REQ-DEMO-003, the view `room` of `pictures.rs`, and the playthrough of the Courtyard, which ends in the Room.

**Indirect light.** The Room has a volume of probes ([REQ-RND-073](../rendering/REQ-RND-073.md)), and the Archive's rooms are inside the same kind of scene. How quickly the indirect light follows the lamps as they light is the renderer's, not this level's. The time it takes for the picture to settle after the last lamp is recorded with the pictures of criterion 5.

**Who does what:**

- The scene change, its frame budget, Restart level and Main menu are REQ-DEMO-005 (proposed under #909).
- The sounds of the lever and the lamps, and the ambience of the Archive, are REQ-DEMO-006 and REQ-DEMO-007 (proposed under #910). Their tests run in the Archive once it exists.
- The lamps that start unlit and light while the game runs need #908 (REQ-CORE-028, proposed). See [REQ-DEMO-014](REQ-DEMO-014.md), Notes.
- The whole game in one recording and a picture of each level are #913.
- The lever and the lamps are [REQ-DEMO-014](REQ-DEMO-014.md), and the plates [REQ-DEMO-015](REQ-DEMO-015.md).
