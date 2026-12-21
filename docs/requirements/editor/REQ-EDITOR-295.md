# REQ-EDITOR-295: While a game plays in the Viewport, a key switches its picture to the editor's camera and back, and the editor's tools work through it

| Field | Value |
|---|---|
| ID | REQ-EDITOR-295 |
| Area | Editor |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #1008; ADR-0130, option 1.2 in its second form, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1008#issuecomment-7897071645) |
| Crates | `vibe-editor` |

## Requirement

While a game plays in the Viewport and the editor has the input, the camera keys and a button of the Viewport SHALL switch the game's picture between the game's camera and a camera of the editor, while the game goes on. The editor's camera SHALL be moved with the editor's camera controls. The editor's tools SHALL work on the picture as they do through the game's camera. The Viewport SHALL say which camera it shows. Giving the input to the game, Stop and the end of the game SHALL give the picture back to the game's camera.

## Rationale

Through the game's camera the user can select and move only what the player sees (REQ-EDITOR-273). ADR-0130 left to issue #1008 a camera of the editor that the game draws from (REQ-CORE-031). The tools then need no change, because each frame carries the view of the camera that drew it.

Today, while the editor has the input during Play, the Viewport shows the tools of the gizmo but neither Focus nor the choices of the view, which belong to the editor's camera (ADR-0130, Decision). The release keys are Shift+F1 by default (`crates/vibe-editor/src/preferences/play.rs`). The camera controls are:

- Alt with a drag of the left, middle or right button to orbit, pan or zoom, and the wheel to zoom (REQ-EDITOR-004);
- the right button without Alt to fly (REQ-EDITOR-142);
- in the 2D mode, panning and zooming in the plane, with no turning (REQ-EDITOR-148).

## Acceptance criteria

1. **The switch.** While the game plays in the Viewport and the editor has the input, the camera keys switch between the game's camera and the editor's. So does a button beside the input indicator.
   - The camera keys are a preference, "Play camera keys" (`play.camera_keys`), Shift+F2 by default.
   - A value equal to the release keys is refused, with the reason, and the setting keeps its value before.
   - While the game has the input, the camera keys go to the game like any other key, and the button does nothing.
2. **Where the editor's camera starts.** The first switch in each Play takes what it can from the frame shown, in this order of precedence:
   - **3D mode.** The editor's camera takes the place, orientation and field of view (or orthographic height) of the frame's view. Its near and far planes are those of the editor's Viewport camera, as a frame's view names no far plane. The framing therefore does not jump, but what the two pairs of planes clip can differ: an object very near or very far may appear or disappear at the switch.
   - **2D mode** (REQ-EDITOR-148). The editor's camera is the 2D camera: orthographic and looking along -Z. It takes only the X and Y of the frame's camera place, and the frame's height when that camera is orthographic, and otherwise the height of the 2D start view. A tilted perspective view of the game is not copied.
   - **No view.** When the frame shown has no view, because the game has no active camera, the camera starts at the start view of the Viewport's mode.

   A later switch in the same Play starts where the user left the editor's camera.
3. **Moving it.** While the editor's camera is shown, the camera controls of REQ-EDITOR-004, REQ-EDITOR-142 and REQ-EDITOR-148 move it from where it is. Focus frames the selection where the game draws it (REQ-CORE-027). Each change reaches the game for its next frame (REQ-CORE-031). In the 2D mode the camera pans and zooms in the plane and does not turn.
   - While the right button flies the camera, W, A, S, D, Q and E fly it and do not choose a tool (REQ-EDITOR-142, criterion 2). Otherwise Q, W, E and R choose the tool, as REQ-EDITOR-273, criterion 2, says.
   - Moving the camera sends the game only the camera. It sends no edit of the scene and no input to the game.
4. **The tools.** The tools, the outline of the selection, the gizmo and picking of REQ-EDITOR-273 work on the frames drawn from the editor's camera, with the view that came with each frame. A frame drawn from the game's camera is still treated with its own view: the switch mixes no frame with the other camera's view. While the game's camera is shown, the Viewport is as REQ-EDITOR-273 says, without Focus.
   - A switch during a drag of a handle ends the drag where it is, as one undo step, as giving the input to the game does (REQ-EDITOR-273, criterion 2).
5. **Saying which camera.** While the game plays in the Viewport, the input indicator (REQ-EDITOR-253, and REQ-EDITOR-278) also says which camera the frame shown was drawn from, "Game camera" or "Editor camera", with the camera keys.
   - The label follows the frame shown, not the request: after a switch it changes with the first frame drawn from the other camera.
   - Where REQ-EDITOR-278 shortens the strip for lack of room, the camera's name and its button go first, before the strip reaches its icon-only state at 24 usable points (REQ-EDITOR-278, criterion 2). The input's own icon and key cap then keep the room that they have without this requirement.
   - Even when the name and button are not shown, the indicator's accessible label still says which camera is shown and names the camera keys, and the camera keys still switch.
   - The indicator does not cover the picture any more than REQ-EDITOR-278 allows.
6. **Back to the game's camera.** The picture goes back to the game's camera when:
   - the user switches back;
   - the input is given to the game, by the release keys or the pill;
   - Play stops;
   - the game ends or crashes;
   - a new Play starts.

   Losing the focus of the window, which gives the input to the editor, does not switch.

   After the input is given to the game, frames drawn from the editor's camera may still be shown until a frame from the game's camera arrives. Until then, no press of a pointer button reaches the game, so a click is never read against the wrong camera.
   - A press held back this way also has its release held back, even when the release comes after a frame of the game's camera is shown.
   - Pointer input opens again only with a frame drawn from the game's camera after the last change of camera. A stale frame of the game's camera, drawn before a later switch whose frames are still to come, does not open it.
   - Keys reach the game as before.
   - G3 chooses how frames are matched to the change of camera that they follow.
7. **Restart Scene.** Restart Scene (REQ-EDITOR-268) keeps the camera that is shown. The game's world starts again, but the editor's camera stays where it was.
8. **The scene's own view.** The editor's camera in Play neither reads nor changes the view of the scene in the Viewport, which Stop shows as before Play. That view is the one of REQ-EDITOR-282.
9. **Where there is no switch.** With "Play in a Window" (REQ-EDITOR-250) there is no button and the camera keys do nothing. A game that does not speak the version of the channel with the camera is refused, as every older game is.
10. **A new size.** A new size of the Viewport keeps the editor's camera where it is, with the aspect of the picture that the game draws: the Viewport's, or that of the game's fixed view (ADR-0077; for pixel art, ADR-0043), which a new size of the pane does not change. This holds with frames through a file and with shared frames (REQ-EDITOR-256, REQ-EDITOR-291), and across a fallback from shared frames to a file.

## Verification

Planned `req_editor_295_*` tests drive the session and the shell, with the game as the test program started again, as the tests of REQ-EDITOR-273 do (`crates/vibe-editor/tests/play_game/game_tools.rs`):

| Criterion | Test |
|---|---|
| 1 | The key and the button with the editor's input, the key passed to the game with the game's input, a setting equal to the release keys refused |
| 2 | The first switch starts at the view of the frame shown, with the editor's near and far; a tilted perspective game camera in a 2D scene gives an orthographic -Z camera at its X and Y; a switch with no game camera starts at the start view; a second switch resumes |
| 3 | Orbit, pan, zoom, fly and Focus each move the camera, and the next frame's view follows; a 2D scene does not turn; Q and E while flying choose no tool; the messages to the game while the camera moves carry no edit and no input |
| 4 | A click and a drag of a handle on an entity that the game's camera does not see; frames queued at the switch keep their own views; a switch during a drag ends it as one undo step |
| 5 | The indicator's text in each state, beside the tests of REQ-EDITOR-253; with the frames from the other camera delayed, the label changes only with the first of them; the strip on both sides of each width where REQ-EDITOR-278 shortens it, and at 24 usable points, with the accessible label and the camera keys checked at each |
| 6 | Each case of the criterion, and the focus lost without a switch. With the frames of the game's camera delayed after the input is given to the game: a click before the first of them reaches the game as neither press nor release; a press held across the first of them sends neither; a stale frame of the game's camera before pending frames of the editor's camera opens nothing; a click after a current frame of the game's camera reaches the game |
| 7 | Restart Scene with the editor's camera shown |
| 8 | The scene's view after Stop is the one before Play |
| 9 | Play in a window; a game of the version before refused |
| 10 | A new size with the editor's camera shown, with a game with a fixed view, and a forced fallback from shared frames to a file while the editor's camera is shown |

The tests run with frames through a file on every system. With IOSurfaces on macOS, and with the shared frames of Linux and Windows once REQ-EDITOR-291 is built, they run where the machine's GPU can share. A test that finds none says in its output that it ran through a file only. No hardware run is claimed for this proposal.

## Notes

The game's side is REQ-CORE-031.

The following amendments are pending before implementation.

- REQ-EDITOR-251: the editor sends the buttons to the game, except a press, and its release, held back by criterion 6 of this requirement.
- REQ-EDITOR-273, criterion 2: "(not Focus or the choices of the view)" holds while the game's camera is shown. While the editor's camera is shown, Focus and the camera controls work, and Q, W, E and R choose no tool while the right button flies the camera (REQ-EDITOR-142, criterion 2).
- The preference joins the list of REQ-EDITOR-252.
- Place criterion 5 in the strip of Verified REQ-EDITOR-278 (#1096). Criterion 8 preserves the scene view of REQ-EDITOR-282 (#748).

Left to G3: the message that carries the camera, how often it is sent while the camera moves, the version of the channel, and the place of the button.
