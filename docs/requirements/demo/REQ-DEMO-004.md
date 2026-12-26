# REQ-DEMO-004: The player can start, pause and leave the demo from its menus

| Field | Value |
|---|---|
| ID | REQ-DEMO-004 |
| Area | Demo |
| Priority | High |
| Status | Implemented |
| Source | [Issue #909](https://github.com/100vibez/vibe-game-engine/issues/909), demo milestone M3; criterion 1 amended for a title made from the Courtyard as it is loaded, criterion 2 for scrolling after Resume (ADR-0167) |
| Crates | `vibe-demo` |

## Requirement

The demo SHALL let a player use the main and pause menus by keyboard alone or
mouse alone, keeping the level still during pause.

## Rationale

`demo/project/Demo.vproject` starts in the Courtyard. Escape releases the cursor
and a left press grabs it in `demo/game/src/player.rs`. Neither pauses the game.
The platformer already uses modal menus and stops physics, animation and game
time in `examples/platformer/src/menus.rs` and `mode.rs`.

## Acceptance criteria

1. The title is made from the project's start scene, the Courtyard, as it is
   loaded, without its player and exits, so that it follows every change to
   the level; a direct start plays the scene instead. The first picture shows
   the title, Start and Quit over a view of the Courtyard. The camera travels
   slowly across it without moving a player or advancing a puzzle. Start enters
   a fresh Courtyard. Escape on the title does nothing. Quit from either
   menu ends the game.
2. In a playable level Escape, a middle press or scrolling down opens pause.
   Show the scroll shortcut so a player without a middle button can pause
   even with the cursor captured. After Resume, scrolling is ignored until
   none has come for 120 ms, so the momentum of a touchpad does not pause
   again; then a wheel pauses at once and a touchpad from the start of its
   next gesture ([ADR-0167](../../decisions/ADR-0167-scroll-units-and-phase.md)).
   Resume or Escape continues the same run.
   Restart level resets the level currently being played, including a direct
   start. Main menu returns to the moving title view. Pause and Resume alone
   never reload a level. Once a change starts, the [loading controls](REQ-DEMO-005.md)
   replace these controls until it finishes or fails.
3. Start and Resume have initial focus in their respective menus. Up, Down,
   Tab and Shift+Tab navigate with wraparound. Enter or Space activates the
   focused button. Hover focuses a button. Pressing and releasing the left
   button on it activates it once. Releasing elsewhere cancels. See
   [menu input](../ui/REQ-UI-003.md) and [input capture](../ui/REQ-UI-004.md).
4. Both menus show a free cursor. Opening or operating a menu cannot also
   walk, jump, turn, use, throw or grab the cursor. Resume restores an
   existing grab only if it was suspended and neither released nor lost
   through focus loss or the release key. Escape releases the grab. Regaining
   focus alone never grabs it. A later gameplay click can capture it.
   Preserve project bindings and [fixed view](REQ-DEMO-001.md) for direct runs.
5. From the first paused picture through the last, keep the same scene,
   camera, framing and visible poses. Temporal antialiasing may settle without
   scene motion. Physics, carrying, plates, doors, exits, gameplay animation
   and level timers stop. Menu input and drawing continue. Resume from the
   retained state without catching up on paused time or replaying menu actions.
6. The line that says how to pause is one line of size 18 at the bottom of the
   screen, on a box that is as wide as the line and less than half as wide as
   a screen of 960 pixels or more ([REQ-UI-002](../ui/REQ-UI-002.md)).

## Verification

Planned tests in `demo/game/tests/` run on disposable projects.

- `start.rs`, `req_asset_021_the_demo_runs_the_start_scene_of_its_project`
  and `req_asset_021_a_direct_start_runs_the_courtyard` (1). Open the project
  without a window.
  Check the first frame against the entities of Menu and the project asset root.
  Separately start Courtyard directly. Assert its player, pickups, plates,
  door and exit and exercise movement and pickup. Exercise fixed view separately.
- `menus.rs`, `req_demo_004_controls` (1–4). From launch exercise every action
  in separate keyboard-only and mouse-only runs, including opening pause, both
  Quit paths, Escape on each menu and a cancelled click. Repeat without a
  middle button. Check initial focus, wrapping and one action per press.
  Test a suspended grab, Escape release and focus loss followed by regain.
  Check the first gameplay step for leaked menu input. In play check WASD or
  arrows, mouse look, Space to jump, E or left click to pick up or drop, F or
  right click to throw, and a remapped binding.
- `menu_texts.rs`, `req_demo_004_the_hint_to_pause_is_one_small_line_in_its_box`
  and `req_demo_004_the_title_keeps_the_width_of_its_buttons` (6), without a
  window, at three sizes of the screen. In the same file,
  `req_demo_004_the_name_of_a_level_that_loads_is_inside_its_box` and
  `req_demo_004_the_reason_of_a_failed_load_is_inside_its_box` (6) lay out the
  loading view and the message of a failed change with the texts that the game
  gives them: a short name, a long one, and a reason wider than the screen.
- `menus.rs`, `req_demo_004_pause` (2, 4–5). Pause with a moving box and a
  door in motion. Compare poses, velocities, held object, puzzle state, times
  and exit count over 120 updates with gameplay input. Compare the first
  resumed step with a control that skipped the pause. Restart must reset them.
- `playthrough.rs`, `the_courtyard_is_played_from_the_recording_to_the_exit`
  and `the_recording_ends_the_same_each_time`, and the
  `req_demo_018_whole_game_*` tests in `playthrough/whole_game.rs`, which
  play the whole game from the title (1–5). No test replays pause and
  restart from a recording. Start the recorded input
  in Menu without fetched content. Retain the ledge, box, plate, gate and
  Room checks of `recordings/courtyard.json`. Replay pause, restart and return
  to Menu in a second test. Repeat with different loading delays, advancing
  gameplay input only when the destination is ready. Compare the order of
  milestones and the final poses at equal gameplay steps across runs.
- With fetched content capture the running game at 1920×1080. Inspect title
  views five seconds apart for continuous slow travel, readable text and
  visible focus. Inspect pause over the Courtyard, compare the background
  outside the menu before and after the wait. Check camera matrices and
  projected landmarks stay fixed even with temporal effects. Keep the pictures.

## Notes

The acceptance PR must amend [REQ-ASSET-021 criterion 6](../assets/REQ-ASSET-021.md)
before startup changes. Replace its grey scene assertion with the entities
of the configured Menu in frame one, keeping the project asset root check.
Retain the direct Courtyard gameplay assertion separately.

### Handoff to [#910](https://github.com/100vibez/vibe-game-engine/issues/910)

Check [menu events](../ui/REQ-UI-009.md) in the controls test. Expect one
`MenuFocusMoved` per user focus change, none for initial focus or repeated
hover, and one `MenuPressed` per accepted button action. Check main menu entry
and departure once per visit. These are cue checks without sound playback.
The audio owner handles music, level loops and their pause and resume policy,
and verifies effects and music volume controls by keyboard and mouse with
persistence in `Config/`. Those audio decisions remain with #910.
