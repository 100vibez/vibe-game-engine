# REQ-DEMO-016: The Archive is made in the editor, stays dark until the power comes back, and is played by a recording

| Field | Value |
|---|---|
| ID | REQ-DEMO-016 |
| Area | Demo |
| Priority | High |
| Status | Accepted |
| Source | [Issue #911](https://github.com/100vibez/vibe-game-engine/issues/911), demo milestone M3 ([roadmap](https://github.com/100vibez/vibe-game-engine/blob/4f6e0145925a126aaeb467b7a7a78d69dbe3bf0b/devlog/roadmap/demo-game.md)), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/911#issuecomment-7897068969) |
| Crates | `vibe-demo` |

## Requirement

The demo SHALL have a level, `Archive.vscene`, made in the editor. It leads from the Courtyard to the Tower through dark rooms of stone and shelves. It holds many lamps that cast shadows and that the lever lights one after another along the rooms, and it keeps pictures of fixed views before and after the power comes back. It SHALL be played from its entrance to its exit by a recording.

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
- The project's render settings (`demo/project/Config/Rendering.json`) have indirect light from probes and a fixed exposure.
- `demo/game/tests/pictures.rs` keeps the views `courtyard` and `room`.
- The fetched content has worn wooden bookshelves, sandstone blocks, a power box, an industrial wall lamp and a hanging industrial lamp, and a loop of dungeon ambience for the Archive (`scripts/fetch_demo_content.json`).
- A spot light takes one of the 24 shadow maps and a point light six. The maps go to the lights nearest the camera, and the other lights shine without shadows (`docs/rendering/shadows.md`).

## Acceptance criteria

1. **Made in the editor.** (headless)
   - `demo/project/Content/Scenes/Archive.vscene` is made and saved in the editor. When the editor opens the saved scene again, it is the same scene.
   - Its entities are grouped as [REQ-DEMO-003](REQ-DEMO-003.md) asks, and the lists of its criteria 1 and 2 name the Archive and its pieces.
   - Its content is fetched by the fetch script, at its size in metres ([ADR-0041](../../decisions/ADR-0041-textures-at-their-size.md)), with its authors in `CREDITS.md`.
2. **Stone and shelves.** (headless) Each room past the plates has walls or a floor of a fetched stone material, and holds shelves of a fetched model.
3. **The way through.** (headless)
   - The Courtyard's exit names `Scenes/Archive.vscene`.
   - The Archive begins in the room of the Room: the same room, in the Archive or as an instance of `Room.vscene`.
   - The Archive's exit names `Scenes/Tower.vscene`, relative to the project's `Content` folder as the other exits' scenes are, as [REQ-DEMO-011](REQ-DEMO-011.md), criterion 5, expects.
   - The exit can be reached only through a door that the lever powers ([REQ-DEMO-014](REQ-DEMO-014.md)).
   - Restart level and Main menu use the routes of REQ-DEMO-005 (proposed under #909), with no other change to them.
4. **The lamps and their order.**
   - (headless) Past the lever there are at least two rooms. Their lamps are point lights and spot lights, powered by the lever, and each is set to cast shadows.
   - (headless) The level has more such lamps than the 24 shadow maps hold at once, so that the sharing of the maps by nearness is shown.
   - (headless) The level gives its route from the lever to the exit as a chain of points: an entity under `Gameplay` whose children, in their order, are the points, as the stops of [REQ-DEMO-009](REQ-DEMO-009.md) are. A lamp's place along the route is the distance along the chain to the point of the chain nearest the lamp. A lamp with a larger place lights in a later fixed step than a lamp with a smaller one. Lamps with the same place light in either order. Each lamp lights in a frame of its own (REQ-DEMO-014, criterion 6).
   - (GPU, fetched content) In each kept view after the power, the lamps that have shadow maps are those that `docs/rendering/shadows.md` gives them to: the lights nearest the camera. The test reads the allocation of the maps in both views.
5. **Indirect light.** (headless) A volume of probes ([REQ-RND-073](../rendering/REQ-RND-073.md)) covers the rooms past the plates, and the level is drawn with the project's render settings, with indirect light from probes.
6. **Dark, then lit.**
   - (headless) Before the power, the rooms past the plates have only the light of lamps that the lever does not power, and of the outside.
   - (GPU, fetched content) The view `archive_lever` shows the plates, the boxes and the lever. In its kept picture before the power, and in its capture of criterion 8, they can be seen.
   - (GPU, fetched content) After the last lamp lights, every room past the lever is lit by its powered lamps.
7. **The recording.** (headless) A recording of input ([REQ-INPUT-013](../input/REQ-INPUT-013.md) to [REQ-INPUT-017](../input/REQ-INPUT-017.md)), played with the fixed step, plays the Archive from its entrance to its exit, without fetched content. It does these acts in this order, and the test checks each one at the fixed step where it happens:
   - it carries a box onto each plate with the carry, and releases it there;
   - it passes the door of the plates. In the step in which the player enters the doorway, each plate has a box of its own on its top, the two boxes are different entities, the player carries neither, and the player is on neither plate;
   - it uses the lever, and the power comes on in that step;
   - the powered door starts to move no later than the next step ([REQ-DEMO-014](REQ-DEMO-014.md), criterion 9);
   - each lamp lights in its step, in the order of criterion 4. This is checked apart from the door, which does not wait for the lamps;
   - the powered door is fully open when the player's collider first reaches its doorway;
   - the player's collider touches the exit in a step that the test states, and in the Update of that frame the game makes exactly one request to change to `Scenes/Tower.vscene`, and none in other frames.

   Each check is of a value that the test states: a position within a stated tolerance, or a state. Two runs in one process are compared step by step, and they are the same. A test fails when the file is not the recording of the level's acts.
8. **Pictures.** (GPU, fetched content)
   - `demo/game/tests/pictures.rs` keeps two views of the Archive, `archive_rooms` along the rooms past the lever and `archive_lever` at the plates and the lever. Each is kept twice: before the power, and after the last lamp lights and the picture has settled ([REQ-RND-053](../rendering/REQ-RND-053.md)). All four pictures are compared with the limits that the test already uses.
   - The same views are also looked at in the running game, before and after the power, with the project's render settings. They are captured with `VIBE_RENDER_CAPTURE_PATH` and `VIBE_RENDER_CAPTURE_FRAME` from the release build. The pull request records how each capture was made, how the power was brought on for it, and what was looked at, including the shelves, the stone and the light that bounces from the lit lamps.
9. **The time of a frame.** (M5)
   - It is measured on an Apple M5, in the release build with the project's render settings, at 2560 × 1440. Whole frames are measured by the clock, over 300 frames: their median, and the time that 99 of 100 frames stay under.
   - It is measured from each view of criterion 8, before the power and with every lamp on, after a warm-up.
   - The numbers, the build, the commit and the steps go into the notes of this file. No limit is set here.

The checks marked "headless" run without a window, a GPU or fetched content. Those marked "GPU, fetched content" need both, as `pictures.rs` does today. The captures and the time of criterion 9 are made by hand, apart from the tests.

## Verification

| Criterion | Test or check |
|---|---|
| 1 | `demo/game/tests/levels.rs`, as for the other levels, checks the Archive's groups, sizes and content. `python3 scripts/fetch_demo_content.py --check-credits` passes. The pull request records the editor's commands used, and a check that opens the saved scene in the editor again and compares it |
| 2 | `levels.rs` reads the material of the walls and floors of each room past the plates, and the models that it holds |
| 3 | `levels.rs` reads the exits of the Courtyard and of the Archive, and checks that every way from the entrance to the exit passes the powered door. The route tests of REQ-DEMO-005 cover Restart level and Main menu once the Archive exists |
| 4 | `levels.rs` counts the powered lamps of each kind that cast shadows, and the shadow maps that they need. It reads the chain of the route, finds each lamp's place, and checks the order of the lamps' steps against their places. The allocation of the maps is read in the test of the views of criterion 8 |
| 5 | `levels.rs` reads the volume of probes and the rooms that it covers |
| 6, 8 | `demo/game/tests/pictures.rs`, with the views `archive_rooms` and `archive_lever`, each before and after the power. The pull request records the captures from the running game and what was looked at |
| 7 | `demo/game/tests/playthrough.rs`, with `demo/game/tests/recordings/archive.json`, made from the acts as `courtyard.json` is, with the ordered checks of criterion 7 |
| 9 | Measured on the M5. The numbers go into the notes of this file |

## Notes

**The limit of the time.** Milestone M4 of the roadmap sets the limits of each level's time per frame, from what shipped engines reach on the same machines. Criterion 9 only measures. A time before the power does not show that unlit lamps cost nothing. That is REQ-CORE-028 (#908), criterion 4, which #908 checks with counters of the renderer.

**The chain of the route.** The points are only marks for the order of the lamps and for the tests. They draw nothing, and the editor shows them as children in the Hierarchy.

**The Room.** Whether `Room.vscene` stays a scene of its own, placed in the Archive as an instance, or its content moves into `Archive.vscene`, is chosen by the pull request that makes the Archive. That pull request also changes what names the Room: the lists of REQ-DEMO-003, the view `room` of `pictures.rs`, and the playthrough of the Courtyard, which ends in the Room. It coordinates this with #913, which keeps a picture of each level.

**Names that #913 uses.** #913 refers to the views `archive_rooms` and `archive_lever` and to `recordings/archive.json`. The recording needs no fetched content, so that the recording of the whole game in #913 runs in CI.

**Indirect light.** How quickly the indirect light follows the lamps as they light is the renderer's, not this level's. The time it takes for the picture to settle after the last lamp is recorded with the pictures of criterion 8.

**Who does what:**

- The scene change, its frame budget, Restart level and Main menu are REQ-DEMO-005 (proposed under #909).
- The sounds of the lever and the lamps, and the ambience of the Archive, are REQ-DEMO-006 and REQ-DEMO-007 (proposed under #910). Their tests run in the Archive once it exists.
- The lamps that start unlit and light while the game runs need #908 (REQ-CORE-028, Accepted). See [REQ-DEMO-014](REQ-DEMO-014.md), Notes.
- The whole game in one recording and a picture of each level are #913.
- The lever and the lamps are [REQ-DEMO-014](REQ-DEMO-014.md), and the plates [REQ-DEMO-015](REQ-DEMO-015.md).
