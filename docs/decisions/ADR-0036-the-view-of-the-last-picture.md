# ADR-0036: Games find points of the window in the view of the last picture

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-14: the pull request that added this record (#651) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-14 |
| Serves | REQ-RND-042. Issue #626 |

## Context

ADR-0014 asks for a point of the window turned into a point of the world, for the active camera and both projections. Three things decide the answer: the place of the camera, its projection, and the size of the picture. They change during a frame: a game moves its camera in the phase `Update`, its place in the world is computed in `Derive`, and the picture is drawn after that.

So a system that asks in `Update` can mean two cameras: the one that the player saw when they clicked, or the one that is moving now. Menus have answered this before: they find the cursor at the size of the last picture (`ScreenSize`, ADR-0029), so that a click lands on what the player saw.

## Options considered

1. **A function that takes the world** and reads the camera when it is called. The camera may have moved already while its place in the world is still that of the frame before, so the answer depends on the order of the systems. A function that takes the world also needs a system that has the world for itself.
2. **Methods of `Camera`** that take its place and the size. The same, and each game has to find the active camera, its place and the size itself.
3. **A value that holds the three**, and a resource with the one of the last picture. Every system of a frame gets the same answer. The same type serves a camera that is not the active one, and a tool with a camera of its own, such as the editor.

For the time when the resource is written:

- **After the picture is drawn**, as `ScreenSize` is. A program without a window draws nothing, so a test or a recorded run (ADR-0031) would have no view.
- **At the start of the frame**, from the world. Nothing runs between the picture and the start of the next frame, so it is the same camera at the same place. It needs no GPU, only `ScreenSize`, which such a program writes itself.

## Decision

Option 3, written at the start of the frame: in the phase `Input`, after the group `StartOfFrame` and before `WindowInput`. A system of that phase that reads it runs after `WindowInput`.

- **`CameraView`** (`vibe-renderer`) is made from a `Camera`, its place and a size (`new`). `ray` gives the ray that is seen at a point of the picture, `point_of` the place of a point of the world in the picture, and `size` the size. It is also the resource.
- **`Ray`** (`vibe-renderer`) has an origin and a direction, `point_at` a distance, and `meets_plane`. The last is what a game in a plane needs to get from the mouse to a point of its world.
- **`CameraViewPlugin`** (`vibe-engine`) writes the resource. `DefaultPlugins` adds it.
- **A ray starts at the near plane**, because nothing nearer is drawn. With perspective the difference to the place of the camera is small. Without it, the near plane can be behind the camera, and what is there is drawn too.
- **There is no resource when there is nothing to tell**: before the first picture and while no camera is active. A view that is made up would give a wrong point without a sign of it. A system takes `OptionalRes<CameraView>`.
- The editor's own ray and `screen_to_ray` are removed.

The public names are for the maintainer to choose: `CameraView`, `Ray` and `CameraViewPlugin`. `CameraView` and `Ray` are in the prelude.

## Consequences

- A label that a game puts on the screen at the place of a moving thing is one picture late, as the view is. `TextInWorld` has no such delay.
- A camera that follows a body is drawn between two steps of the simulation (ADR-0022), and the view has it where it was drawn.
- With several cameras in one window (step 5 of the renderer's plan), each part of the window will need a view of its own. The type stays as it is, and one resource is then not enough.

## Not decided here

- Finding the object or the sprite under a point.
