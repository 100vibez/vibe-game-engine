# REQ-DEMO-001: The demo holds the eye at a view that an environment variable names

| Field | Value |
|---|---|
| ID | REQ-DEMO-001 |
| Area | Demo |
| Priority | Medium |
| Status | Verified |
| Source | Issue #795 |
| Crates | `vibe-demo` |

## Requirement

When the environment variable `VIBE_DEMO_VIEW` names an eye and a point, the demo game SHALL show the level from that eye towards that point in each frame, whatever the mouse does.

## Rationale

The pictures of the levels that a review compares are taken with the engine's `VIBE_RENDER_CAPTURE_PATH` and `VIBE_RENDER_CAPTURE_FRAME`, from `target/release/vibe-demo`. The view was the camera of the player, which the mouse turns: a picture taken while the mouse moved over the window looked elsewhere, and two pictures of the same level could not be compared. The test of the pictures (`demo/game/tests/pictures.rs`) places its camera in code and draws without a window, so it is no help for the game as the player sees it.

## Acceptance criteria

1. `VIBE_DEMO_VIEW=<x>,<y>,<z>,<tx>,<ty>,<tz>` puts the eye at the first point, in metres in the world, and turns it towards the second, not rolled.
2. Motion of the mouse does not turn or move the view while the variable names a view.
3. A value that is not six finite numbers, or whose two points are the same, is not a view: the game says so in its log and runs as without the variable.
4. Without the variable, the mouse turns the view as before.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_demo_001_a_view_is_six_numbers` and `req_demo_001_the_view_looks_at_the_target` in `demo/game/src/view.rs` |
| 2 | `req_demo_001_the_fixed_view_holds_the_eye_whatever_the_mouse_does` in `demo/game/tests/fixed_view.rs`: thirty frames of mouse motion, and the eye is where the view says |
| 3 | `req_demo_001_a_view_is_six_numbers`: an empty text, three and seven numbers, a word, the same two points and a number that is not finite |
| 4 | `req_demo_001_without_a_fixed_view_the_mouse_turns_the_eye` in `demo/game/tests/fixed_view.rs` |

## Notes

The view is a resource of the demo (`FixedView`) that `vibe_demo::game` adds when the variable is set; a test adds it with `Game::resource`. It is a tool for pictures and reviews, not a camera of the game.
