# ADR-0130: The game sends the view of its camera and the places of the selection with each frame, and the editor draws its gizmo, the outline and picking over the game's picture

| Field | Value |
|---|---|
| Status | Accepted by the maintainer on 2026-12-25, with the amendment of 2026-12-20 for #1096. Built with #1009, the pull request that added this record; the amendment with #1174 and #1176 |
| Date | 2026-12-16 |
| Serves | Issue #951, found by #920; [REQ-EDITOR-273](../requirements/editor/REQ-EDITOR-273.md), [REQ-CORE-027](../requirements/core/REQ-CORE-027.md). Changes REQ-EDITOR-250 (criterion 3), REQ-EDITOR-252 (criterion 6) and REQ-EDITOR-253 (criterion 2). The amendment serves [REQ-EDITOR-278](../requirements/editor/REQ-EDITOR-278.md) |
| Follows | [ADR-0076](ADR-0076-play-in-the-viewport.md) ("Input goes back to the editor"), [ADR-0103](ADR-0103-the-channel-to-the-editor-and-frames-through-a-file.md), [ADR-0137](ADR-0137-frames-as-iosurfaces-on-macos.md), [ADR-0115](ADR-0115-changes-to-a-scene-reach-the-running-game.md) and [ADR-0120](ADR-0120-the-edit-message-and-what-stop-does-with-edits.md): version 8 of the channel (6 is Restart Scene, #993; 7 is assets read again, #997) |

## Context

Since ADR-0115 an edit of the scene during Play reaches the game in the Viewport, and a gizmo drag sends the transform at each frame of the drag. But while the game plays in the Viewport the editor draws nothing of its own over the game's picture (REQ-EDITOR-250, criterion 3): no gizmo, no outline of the selection, and a click picks nothing. An entity can be moved during Play only with the Inspector's fields. Checked on `develop` at a6021090:

- **The editor knows nothing of the game's view.** The game draws each frame with the active camera of its world (`active_camera`, `crates/vibe-engine/src/render/extraction.rs`) and keeps how that camera showed the world, the resource `CameraView` (REQ-RND-042, `crates/vibe-engine/src/render/camera_view.rs`). The channel's `ToEditor::Frame` says the set, the slot and the number of a frame, nothing of its camera.
- **The editor does not know where the game has its entities.** The scene is what the editor edits; physics moves the bodies of the game, and the game moves its own entities. The game draws a body between its last two steps (`between_steps`, REQ-PHYS-003), not at its `Transform`. An entity of the scene has the same id in both (ADR-0115), through `EntityIdMap`.
- **The gizmo and picking of the editor** work with a `View` of the editor's camera: rays from points of the pane and points of the world on the pane (`crates/vibe-editor/src/shell/viewport/mod.rs`). Picking meets the triangles of the meshes of the scene, read by the editor itself (`Shapes`, `crates/vibe-editor/src/shapes.rs`), at the world matrices of the scene. The outline of the selection is drawn by the editor's renderer from the depth of its own picture.
- **The input.** The game has the pointer and the keys from Play on; Shift+F1, a click outside the Viewport and the loss of the focus give them to the editor; a click into the Viewport gives them back to the game (REQ-EDITOR-252), whatever the editor would do with that click.
- **A body that a drag holds falls.** Each frame of a drag sets the body's place; between two frames gravity gives it speed, which the next edit leaves, so a held body shakes ever more and drops when let go with the speed of the whole drag (measured below).

### How shipped editors let the user move things during play

- **A view of the scene beside the view of the game.** The editor's own view, with its own camera, shows the playing world, which is in the editor's process; its gizmo moves the objects of the running game. The view of the game shows only the game. The changes are thrown away at the end of play.
- **Leaving the player.** In the one view, a key detaches the user from the player: the game goes on, the view gets the editor's free camera, and a click selects and the gizmo moves what the running world has; the same key gives the view back to the player. A mode that simulates without a player starts detached.
- **A game in its own process, shown in the editor.** The view of the game has a switch between giving the input to the game and selecting: in the second, a click in the game's picture selects the object under it in a tree of the running game's objects, and a second switch lets the user fly the game's camera, or makes the camera of the editor's own 3D view drive the game's. The game draws with that camera; its own code does not know. The objects are changed in an inspector, not with a gizmo over the game.
- **Pause and edit.** Every one pauses and steps; while paused, the user edits as in the other modes.

A gizmo over a picture that another process draws, as here, has to know that picture's camera and where the objects are in it; editors with the game in their own process know both.

### Measurements

The demo, Courtyard, the Box on the ledge (a dynamic body), on the M5. A drag that lifts the Box 1 m and holds it, with the game's place of the Box read from the frames the editor shows:

| | The Box while the drag holds it, 2.075 m up |
|---|---|
| Without stopping the body | between 1.83 and 2.07 m, lower with each second; let go, it falls with the speed gathered |
| With an edit of the place stopping the body | 2.068 to 2.070 m |

While the pointer moves, the gizmo is under the pointer at once and the picture follows two to three frames later: the latency of the game's frames (ADR-0103).

## Options considered

### 1. Where the editor's tools see the game

1. **Through the game's camera, over the game's picture.** With each frame the game says the view of the camera that drew it and where the entities that the editor watches are drawn. The editor draws its gizmo and the outline with that view, at those places, over that frame, and finds what a click hits along the ray of the game's camera. What the user sees is what he moves.
2. **Through the editor's free camera.** A key switches the Viewport to the editor's camera while the game goes on. Either the editor draws its own picture of the scene, which needs every transform of the game in each frame and still shows the scene and not the game (its particles, its spawned entities, its materials that code changed), or the game draws from a camera that the editor gives (a camera override), and the tools of option 1.1 work on that picture as they are.
3. **Both**: 1.1 now; 1.2 by the game drawing from the editor's camera, as a later step that needs the messages of 1.1 and one more.

### 2. Where the gizmo is

1. **Where the game draws the entity**, as the game says with the frame, and its own transform under the parent where the game draws the parent. A drag starts there and sets the transform from there (option 3.1 of ADR-0115: the edit wins for the values that it changes).
2. **Where the scene has it.** A body that fell is not where its gizmo is.

### 3. What a click hits

1. **The editor's triangles at the game's places.** On a click the editor asks the game where every entity of the scene with a mesh or a sprite is drawn; with the answer it meets the triangles that it has of those meshes, as in its own picture, along the ray of the game's camera. One message each way per click; no change of the renderer.
2. **The depth or the ids of the game's picture.** The game would draw an id of each entity into a buffer of its frame, or send its depth; precise to the pixel, also for what the editor cannot read, but a pass and a texture more in every frame of every game, for a click now and then.
3. **The game picks.** The game would meet its own meshes; it keeps them on the GPU, not their triangles, and would need the editor's code for it.

### 4. The outline of the selection

1. **Drawn by the editor from the triangles at the game's places**, with the egui painter: the outline of the convex hull of the corners of the meshes of each selected entity and of what is under it, as the game's camera sees them. Without the depth of the game's picture it goes around what hides the selection too.
2. **Drawn by the editor's renderer**, as in its own picture, from a depth of the selected meshes at the game's places with the game's camera; exact, with the dimmed parts behind something, but a second camera and a second set of places in the editor's renderer.
3. **Drawn by the game**: an outline pass in the game's renderer for the watched entities. Editor's code in every game.

### 5. The input

1. **While the editor has the input, the Viewport is the editor's.** A click selects what the game draws there, or grabs a handle of the gizmo; the release keys give the input to the game again, and so does a click on the pill that says who has it. Like leaving the player and taking it again with one key.
2. **A click into the Viewport still gives the input to the game**, except on a handle of the gizmo; picking needs another gesture, such as a key held. The editor knows a handle at once, but not what the game draws under the pointer: a click that hits nothing cannot wait for the answer before it decides.
3. **A switch in the Viewport** between input to the game and selecting, as the editor that shows a game of its own process does. A third state beside "the game has the input" and "the editor has it".

### 6. A body that a drag holds

1. **An edit that sets the place of a dynamic body stops it** in the game: its `Velocity` is set to zero, which physics applies (REQ-PHYS-004). The body rests where the edit put it, and falls from rest when the drag lets go.
2. **The body is made kinematic during a drag**, and dynamic again after: a change of the body type at each start and end, which the edit message does not have.
3. **Nothing**: the body falls between the frames of the drag.

## Decision

Option 1.3, in this order: **1.1 now**, 2.1, 3.1, 4.1, 5.1 and 6.1. Option 1.2 in its second form (the game draws from the editor's camera) is a later step of its own (issue #1008): it needs one message more, and the tools of this step then work on its picture unchanged.

- **Version 8 of the channel.** `ToEditor::Frame` gets a `FrameView`: the game's `CameraView` of the frame, now serialisable, in pixels of the frame, and the places (`Placed`: id, world matrix as drawn, world matrix of the parent as drawn) of the entities that `ToGame::Watch` named. `ToGame::Watch(ids)` is the editor's selection, sent when it changes. `ToGame::AskPlaces` gets `ToEditor::Places`: every entity of the scenes of the world with a `Mesh` or a `Sprite`, by id, at its drawn world matrix. The game measures the view after it draws the frame, before any system runs, so view and places are those of the picture.
- **The editor** keeps, with each frame that waits to be shown, what the game said of it, and takes it when it shows the frame. The Viewport stretches the frame over the pane, so a point of the pane is a pixel of the frame by the frame's size over the pane's, across and down.
- **While the game has the input** nothing of this is drawn or done: the game gets the clicks.
- **While the editor has the input** the Viewport shows the tools (Select, Move, Rotate, Scale, the space and snapping; not Focus or the choices of the view, which are the editor's camera), the outline of the selection and the gizmo at the game's places. A drag of a handle starts from the game's place and sets the transform at each frame of the editor, also while the pointer holds still. A click selects what is under it, with Ctrl (Cmd) added or taken out, in the Hierarchy too.
- **The release keys toggle**, and the pill of REQ-EDITOR-253 gives the input to the game when clicked; its hint says so.
- **An edit that sets the position, rotation or scale of a dynamic body sets its velocity to zero** in the game (REQ-CORE-027).

### Amendment of 2026-12-20 for the Play input strip (#1096)

For embedded Play, apply the decision above to the game picture below the strip, or to the whole pane when the strip is hidden. During resize, stretch the last displayed frame over the current picture until the new frame is shown. A frame waiting to be shown does not change the mapping. Subtract the current picture origin and scale each axis from picture points to displayed frame pixels for pointer input and picking. Use the inverse for the outline and gizmo, with the view and places of that frame.

The strip is outside the picture. A drag begun in the picture still receives its release over the strip. The editor’s input button also accepts a fresh Space or Enter press while focused (REQ-EDITOR-252 and 278). The frame and channel protocol are unchanged.

## Consequences

- A game built with an engine before this change speaks version 7 or earlier and is refused with the message to build it again, as before every version.
- #993 (Restart Scene) and #997 (assets read again) each take a version of the channel too; whichever merges after another takes the next number. Only the number and the list in the documentation of `CHANNEL_VERSION` conflict.
- A click into the Viewport no longer gives the input to the game: a user who took the input with Shift+F1 gives it back with Shift+F1 or the pill. REQ-EDITOR-252 changes.
- The gizmo's place lags the game's picture by nothing during a drag (it is where the drag put the entity) and the picture lags the gizmo by the game's two to three frames; the outline is where the game drew, so it lags with the picture.
- What the editor cannot read it cannot pick: sprites, tiles and text are not picked in the game's picture yet; meshes are. The outline of a concave mesh is its convex hull, and it is drawn over what hides the selection.
- The Inspector shows the scene's values, not the game's (ADR-0115, option 6, a later step); the gizmo is where the game has the entity, so after a body fell the two differ until the user moves it.
- An entity that the game removed has no place and no gizmo; one that the game spawned is not in the scene and is not picked.

## Not decided here

- The editor's camera in the game's picture (option 1.2 by a camera that the editor gives the game, issue #1008).
- An outline that the editor's renderer draws with the depth of the selection at the game's places (option 4.2).
- Picking sprites, tiles and text of the game.
