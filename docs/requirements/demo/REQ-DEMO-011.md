# REQ-DEMO-011: The Tower is made in the editor, ends at a last switch, shows a far view and is played by a recording

| Field | Value |
|---|---|
| ID | REQ-DEMO-011 |
| Area | Demo |
| Priority | High |
| Status | Implemented |
| Source | [Issue #912](https://github.com/100vibez/vibe-game-engine/issues/912), demo milestone M3 ([roadmap](https://github.com/100vibez/vibe-game-engine/blob/7e714a4800ef9f53d08963861cadbad728b6912f/devlog/roadmap/demo-game.md)), [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/912#issuecomment-7897068020) |
| Crates | `vibe-demo` |

## Requirement

The demo SHALL have a level, `Tower.vscene`, made in the editor. Its climb ends at a last switch at the top, and that switch asks once for the end scene. The level SHALL show a far view from the top that is kept as a picture, and it SHALL be played from its start to the last switch by a recording.

## Rationale

The [roadmap](https://github.com/100vibez/vibe-game-engine/blob/7e714a4800ef9f53d08963861cadbad728b6912f/devlog/roadmap/demo-game.md) describes the Tower as level 3: climbed "to the top, where the last switch ends the game", to show "height and a far view". The demo's levels are made in the editor, without editing a scene by hand. Issue #912 is done when:

- a recorded playthrough plays the level from its start to the last switch;
- a picture from fixed views, including the far view from the top, is kept and compared;
- that picture is looked at as a player sees it.

The end scene belongs to #913, which depends on this level. So this requirement proves the request for the end scene with a fixture. The real handover is checked under #913.

## Acceptance criteria

1. **Made in the editor.**
   - `demo/project/Content/Scenes/Tower.vscene` is made and saved in the editor. When the editor opens the saved scene again, it is the same scene.
   - Its entities are grouped as [REQ-DEMO-003](REQ-DEMO-003.md) asks.
   - Its content is fetched by the fetch script, at its size in metres ([ADR-0041](../../decisions/ADR-0041-textures-at-their-size.md)), with its authors in `CREDITS.md`.
2. **The last switch.** At the top, using the switch makes exactly one request to change to the end scene with the resolved content key `Scenes/End.vscene`. The request goes through the scene change of REQ-DEMO-005 (proposed under #909). A second use, while that change is pending or after it, makes no second request.
3. **The far view.**
   - **Kept pictures.** `demo/game/tests/pictures.rs` keeps two pictures of the Tower from fixed views: one at the summit, looking out over the earlier levels, and one at the start of the climb. That test draws without a window, with a camera it places in code (`draw`), which is not the player's view. Both pictures are compared with the limits the test already uses.
   - **In the running game.** The same two views are also looked at in the game itself:
     - held with `VIBE_DEMO_VIEW` ([REQ-DEMO-001](REQ-DEMO-001.md));
     - captured with `VIBE_RENDER_CAPTURE_PATH` and `VIBE_RENDER_CAPTURE_FRAME` from the release build of the game;
     - with the project's render settings.

     In the summit view, the earlier levels are visible. The pull request records the capture settings, the steps to reproduce the captures, and what was looked at.
4. **The recording.** A recording of input ([REQ-INPUT-013](../input/REQ-INPUT-013.md) to [REQ-INPUT-017](../input/REQ-INPUT-017.md)), played with the fixed step, plays the Tower from its start to the use of the last switch. It does these acts in this order, and the test checks each one at the fixed step where it happens:
   - it builds the stack of each stage, and that stack holds the stage's boxes;
   - it climbs the stack onto the ledge, and the player stands on the ledge;
   - it boards the platform and rides it from one stop to the next, grounded on it;
   - it uses the last switch, which makes its one request.

   Each check is of a value that the test states: a position within a stated tolerance, or a state. So a run that fails in the same way twice does not pass. Two runs in one process are also compared step by step, and they are the same. A test fails when the file is not the recording of the level's acts.
5. **The routes.** The level before the Tower, the Archive of #911, leads to the Tower through its exit. Restart level reloads the Tower at its start. Main menu leaves the Tower for the menu. These use the routes of REQ-DEMO-005 (proposed under #909), and need no other change to them.

## Verification

| Criterion | Test or check |
|---|---|
| 1 | `demo/game/tests/levels.rs`, as for the other levels, checks the Tower's groups, sizes and content. `python3 scripts/fetch_demo_content.py --check-credits` passes. The pull request that makes the Tower records the editor's commands used, and `req_demo_011_the_tower_reopens_after_saving` in `crates/vibe-editor/tests/game_components/tower.rs` opens, saves and reopens the scene in the editor |
| 2 | Test `req_demo_011_use_at_the_top_requests_end_once` in `demo/game/tests/pieces/summit.rs`, with a fixture that stands for the end scene. Assert the resolved key `Scenes/End.vscene` and exactly one change request even after a second use. The real handover to the end scene is checked by #913 |
| 3 | `demo/game/tests/pictures.rs`, with the views `tower_start` and `tower_top`, run with a GPU on fetched content. Both offscreen comparisons passed. Release captures with `VIBE_DEMO_VIEW` and inspection in the running game remain pending |
| 4 | `demo/game/tests/tower_route.rs`, with `demo/game/tests/recordings/tower.json`, made from the acts as `courtyard.json` is, with the ordered checks of criterion 4 |
| 5 | `demo/game/tests/archive.rs` checks the Archive exit request. Restart and Main menu await REQ-DEMO-005 (#909). `demo/game/tests/pieces/recovery.rs` checks the back wall and automatic restart when a player or crate falls out of the Tower |

## Notes

**Who does what:**

- REQ-DEMO-005, proposed under #909, owns the scene change and its frame budget.
- The end scene, its handover and the recording of the whole game belong to #913.
- The sounds of the level belong to REQ-DEMO-006 and REQ-DEMO-007, proposed under #910.
- The platform and the stack are [REQ-DEMO-009](REQ-DEMO-009.md) and [REQ-DEMO-010](REQ-DEMO-010.md).

**The destination.** The scene is `Content/Scenes/End.vscene`. The request uses the key relative to the content root.
