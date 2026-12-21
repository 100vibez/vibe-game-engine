# ADR-0151: A camera for drawing the game in the Viewport

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1210) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-CORE-031](../requirements/core/REQ-CORE-031.md), [REQ-EDITOR-295](../requirements/editor/REQ-EDITOR-295.md), issue #1008 |

## Context

An object behind the player can be selected in the Hierarchy but cannot be
seen through the player's camera. ADR-0130 left a second view for this case.
The game must continue to follow its player while the author looks elsewhere.
Frames can still be in flight when the author hands input back.

## Options considered

- Moving the scene camera changes gameplay, including rays cast from the pointer.
  Saving and restoring its transform would also overwrite moves made by the game.
- Drawing a second copy of the scene in the editor would miss changes that
  only the running game knows about.
- Give the game a lens for drawing only. The existing frame description then
  tells the editor how to draw its tools, even during a switch.

## Decision

Use the third option. Channel version 9 adds `ToGame::Camera`. Send a numbered
request on each switch and whenever navigation changes the pose or projection.
It carries a world matrix and a perspective or orthographic projection including
the clipping planes. An absent pair returns drawing to the game. Sequence zero
starts each Play with the game's camera. The two read-only getters on
`CameraView` expose the orientation including roll and the height at unit
depth so the editor can start from the displayed lens.

The game takes requests between frames. Keep the request private to the
Viewport channel across resizes, store changes and Restart Scene. After
extracting the scene with the player's camera, replace only the matrices,
camera position and clipping planes for drawing. Keep the game's exposure,
grid, parallax, listener and gameplay view. Both lenses use the game's
display mapping. A windowed game has no such channel.

Culling, shadows and visible tiles follow the drawing lens. With adapting
exposure, the exposure pass reuses the player's last factor without metering
the editor picture. The per-frame `PassResources::hold_exposure` flag defaults
to false. Before the first player frame the factor stays at one. Metering
starts or resumes on the next player frame. This avoids drawing a second
picture and means brightness changes out of sight are metered on return.
Temporal smoothing can leave a ghost for a few frames after a switch.

Attach the request number and owner to each frame's existing `FrameView`
along with the view that drew it. Use the displayed frame for the label,
picking and tools. Handing input back requests the game camera. Until a game
frame matches that last number, withhold button presses and their matching
releases, even if a release comes later. Comparing only the owner would
allow an older game frame to admit a click after two quick switches.

## Consequences

Older games must be rebuilt. No scene field, gameplay switch or additional
texture is needed. The free view belongs only to one Play. Shift+F2 is the
default for `play.camera_keys`. Show the switch to the right of the centred
input indicator only where both camera names and their shortcut fit without
shrinking the indicator. Keep the camera and keys in its accessible name.
