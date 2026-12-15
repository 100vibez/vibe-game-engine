# REQ-DEMO-001: The demo holds the eye at a view that an environment variable names

| Field | Value |
|---|---|
| ID | REQ-DEMO-001 |
| Area | Demo |
| Priority | Medium |
| Status | Verified |
| Source | Issue #795, issue #919 |
| Crates | `vibe-demo` |

## Requirement

When the environment variable `VIBE_DEMO_VIEW` names an eye and a point, the demo game SHALL show the level from that eye towards that point in each frame, whatever the mouse and the keys do, and whatever the length of the frames.

## Rationale

The pictures of the levels that a review compares are taken with the engine's `VIBE_RENDER_CAPTURE_PATH` and `VIBE_RENDER_CAPTURE_FRAME`, from `target/release/vibe-demo`. The view was the camera of the player, which the mouse turns: a picture taken while the mouse moved over the window looked elsewhere, and two pictures of the same level could not be compared. The test of the pictures (`demo/game/tests/pictures.rs`) places its camera in code and draws without a window, so it is no help for the game as the player sees it.

Issue #919: the view was still under the player, and the renderer draws what is under a body where the body is drawn, between its last two fixed steps (REQ-PHYS-003). When the player moved, the eye was drawn up to a few centimetres from where the view put it, by an amount that depended on the length of the frames. The player moved when keys reached the window, which takes the focus when it opens: in four of six runs measured, someone typing in another window walked and jumped the player, and the eye was drawn up to 8 cm away in the frames of the motion.

## Acceptance criteria

1. `VIBE_DEMO_VIEW=<x>,<y>,<z>,<tx>,<ty>,<tz>` puts the eye at the first point, in metres in the world, and turns it towards the second, not rolled.
2. Motion of the mouse does not turn or move the view while the variable names a view.
3. A value that is not six finite numbers, or whose two points are the same, is not a view: the game says so in its log and runs as without the variable.
4. Without the variable, the mouse turns the view as before.
5. While the variable names a view, keys do not make the player walk, jump, pick up or throw.
6. While the variable names a view, the eye is drawn at the same place and turned the same way in two runs at the same frame, also when the frames of the runs have other lengths and keys reach the window in one of them.

## Verification

| Criterion | How |
|---|---|
| 1 | `req_demo_001_a_view_is_six_numbers` and `req_demo_001_the_view_looks_at_the_target` in `demo/game/src/view.rs` |
| 2 | `req_demo_001_the_fixed_view_holds_the_eye_whatever_the_mouse_does` in `demo/game/tests/fixed_view.rs`: thirty frames of mouse motion, and the eye is where the view says |
| 3 | `req_demo_001_a_view_is_six_numbers`: an empty text, three and seven numbers, a word, the same two points and a number that is not finite |
| 4 | `req_demo_001_without_a_fixed_view_the_mouse_turns_the_eye` in `demo/game/tests/fixed_view.rs` |
| 5 | `req_demo_001_keys_do_not_move_the_player_under_a_fixed_view` in `demo/game/tests/fixed_view.rs`: walking, walking with a jump, and the player stays where it stood |
| 6 | `req_demo_001_two_runs_give_the_same_camera_at_the_picture_frame` in `demo/game/tests/fixed_view.rs`: one run with frames of one fixed step and no keys, one with frames of 7 to 31 ms and keys that walk and jump; at frame 300 the eye is drawn at the same place in both, where the view says |

## Notes

The view is a resource of the demo (`FixedView`) that `vibe_demo::game` adds when the variable is set; a test adds it with `Game::resource`. It is a tool for pictures and reviews, not a camera of the game. While it is set, the view of the player leaves the player and stays in the world, so that it is not drawn between two fixed steps of the player; the player stands still, so that keys do not change the level that the pictures show.
