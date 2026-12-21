# REQ-CORE-031: A game in the editor's Viewport draws from a camera that the editor gives it, without its world knowing

| Field | Value |
|---|---|
| ID | REQ-CORE-031 |
| Area | Core |
| Priority | Medium |
| Status | Accepted |
| Source | Issue #1008; ADR-0130, option 1.2 in its second form, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/1008#issuecomment-7897071645) |
| Crates | `vibe-engine` |

## Requirement

A game that the editor plays in its Viewport (REQ-CORE-019) SHALL, while the editor gives it a camera, draw each frame from that camera in place of its active camera. Nothing that the game's world holds or its systems read SHALL change because of it. Each frame SHALL say the view of the camera that drew it. When the editor takes its camera back, the game SHALL draw from its active camera again.

## Rationale

ADR-0130 lets the editor's tools work over the game's picture through the camera that drew it (REQ-CORE-027, REQ-EDITOR-273). What that camera does not see, such as an object behind the player or far away, cannot be selected or moved. The ADR chose, as a later step, that the game draws from a camera that the editor gives, "without its systems knowing". The view that comes with each frame is then the editor's, so the gizmo, the outline and picking work unchanged.

Today the game draws with the active camera of its world (`active_camera`, `crates/vibe-engine/src/render/extraction.rs`), or with a default camera when none is active. It writes how that camera shows the world into the resource `CameraView` at the start of each frame (`crates/vibe-engine/src/render/camera_view.rs`, REQ-RND-042). The game's own code may read that resource, for example to turn the pointer into a ray. Other things follow the active camera: a `Parallax` (`followed`), the grid of pixel art, the camera's exposure, and the `AudioListener` on the entity that hears.

## Acceptance criteria

1. **Drawing from the editor's camera.** While the editor gives a camera, each frame that the game starts is drawn from it. The camera gives the place, the orientation and the projection, perspective with its field of view or orthographic with its height, with its near and far planes. A frame started before the camera came, or before it was taken back, is drawn wholly with the camera it started with.
2. **The world does not know.** While the editor's camera is given, nothing the game's world holds changes because of it: entities, components and resources stay as they would be. That includes:
   - the active camera and its `Transform`;
   - the resource `CameraView`, which stays that of the game's active camera, or absent when it has none;
   - the `AudioListener`, so the sound is still heard where the game's listener is.

   The game's own systems run as they would without the editor's camera.
3. **What still follows the game's camera.** While the editor's camera is given, each of these keeps following the game's active camera:
   - the exposure of the picture;
   - a `Parallax`;
   - the grid of pixel art.

   The picture's size and its fixed view (ADR-0077; for pixel art, ADR-0043) stay the game's. When the game has no active camera, these are what the game uses today without one.
4. **The view of each frame.** The `FrameView` of a frame drawn from the editor's camera carries the `CameraView` of that camera, in pixels of the frame. This holds also when the game has no active camera. Its places are those of REQ-CORE-027, the drawn world matrices of the watched entities and their parents, which the camera does not change. `ToEditor::Places` answers as before.
5. **Taking the camera back.** When the editor takes its camera back, the next frame that the game starts is drawn from its active camera and says its view. When the game has no active camera, the frame is drawn from the default camera, as today, and its view is none (REQ-CORE-027, criterion 1).
6. **The end of the channel.** When the channel closes, or the game is started again for a new Play, no camera of the editor is left: the game draws from its active camera.
7. **Any store of frames.** The camera and the view of each frame are the same with frames through a file (ADR-0103), as IOSurfaces on macOS (REQ-CORE-020), and with the shared frames of Linux and Windows (REQ-CORE-029, REQ-CORE-030), across a new size and a fallback to a file.
8. **A game in its own window.** A game that plays in a window of its own, or a shipped game, has no editor's camera and draws as today.

## Verification

The tests are planned in `crates/vibe-engine/src/editor_channel/`, beside `sight_tests.rs`, with the game in a test world as the tests of REQ-CORE-027 have it:

| Criterion | Test |
|---|---|
| 1, 4, 5 | Frames before, during and after an editor's camera: the view of each frame is that of the camera that drew it, and a frame in flight at the switch keeps its camera. Perspective and orthographic cameras are both covered. A game without an active camera sends the editor's view while it is given, and none after. |
| 2 | A world with an active camera, a system that reads `CameraView` and an `AudioListener`: their values and the world's entities are the same with and without the editor's camera. The same while the game moves its active camera, makes another camera active, and removes its camera; the game's `CameraView` follows its own camera each time. |
| 3 | The exposure, a `Parallax` and a grid of pixel art follow the game's camera, and the fixed view keeps its size |
| 4 | The places of watched entities are the same under both cameras |
| 6 | The channel closed while the editor's camera is given; a new Play draws from the game's camera |
| 7 | The view of each frame with frames through a file on every system, and with the shared store of each system where a GPU can share. A test that finds no such GPU says in its output that it checked the file only. |
| 8 | The existing tests of a game without the channel |

The pictures are compared with a frame drawn by a scene camera at the same place and projection, pixel by pixel within the tolerance of the existing picture tests. No hardware run is claimed for this proposal: the tests of criterion 7 on Linux and Windows wait for REQ-CORE-029 and REQ-CORE-030.

## Notes

The editor's side is REQ-EDITOR-295.

Before implementation, amend REQ-CORE-027 criterion 1 to read as follows. "The view of a frame is that of the camera that drew it, in pixels of the frame: the editor's camera while the editor gives one (REQ-CORE-031), else the active camera of the game's world when the frame was drawn; without either it is none."

Left to G3:

- the message of the channel that gives and takes back the camera;
- the version of the channel. #861 (REQ-CORE-029, REQ-CORE-030) also adds to the channel; neither fixes a version number for the other, and each pull request takes the next number when it is merged;
- how the renderer is given the camera without touching the world.

Exposure follows the game's camera. The game has no opt-in to detect the editor's camera and keeps its own view for gameplay.
