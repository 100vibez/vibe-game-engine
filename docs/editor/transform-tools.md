# Transform Tools

The transform tools change the position, rotation and scale of one entity by dragging a gizmo in the viewport. This is the only way to change a transform in the editor.

## Choosing a tool

| Tool | Toolbar button | Key | Gizmo |
|---|---|---|---|
| Select | Sel | Q | None |
| Move | Move | W | Three arrows |
| Rotate | Rot | E | Three rings |
| Scale | Scl | R | Three lines that end in a small cube |

The keys work only while the pointer is over the viewport. The Move tool is active when the editor starts. The active tool's button is blue, and its name is shown in the top left corner of the viewport.

## Using a gizmo

1. Select an entity. The gizmo appears at its position.
2. Move the pointer over a handle. The handle becomes brighter.
3. Hold the left button and drag. Release to finish.

Red is the X axis, green is Y and blue is Z. The gizmo keeps the same size on screen when the camera moves closer or further away.

With several entities selected, the gizmo is placed on the first one and only that entity changes.

| Tool | Handle | Effect |
|---|---|---|
| Move | An arrow | Moves the entity along that world axis |
| Rotate | A ring | Rotates the entity around that world axis, through the entity's position |
| Scale | A line or its cube | Multiplies the scale value of that axis. One drag can change it by a factor between 0.1 and 10 |

A click in the viewport that does not hit a handle selects the entity under the pointer, or clears the selection.

## Undo

A drag becomes one undo step when the button is released. Drags on the same entity that follow one another are merged: after a move, a rotate and a scale of one entity, a single Ctrl+Z puts back the transform it had before the first drag.

## Known limitations

- **Axis handles only.** There are no handles for moving in a plane, moving freely, rotating in the screen plane or scaling all three axes at once.
- **World axes only.** The handles always point along the world axes, also for a rotated entity. The Scale tool still changes the entity's own X, Y or Z scale value, so on a rotated entity the handle does not point in the direction that grows.
- **One entity at a time.** A multi-selection cannot be transformed together.
- **Parents are ignored.** The gizmo is placed at the entity's own position values, and a child is not moved when its parent is.
- **No snapping** to a grid or to angle steps, and no numeric entry. The Inspector shows the transform but its fields cannot be edited.
- **A drag cannot be cancelled.** Escape does nothing. Release the button and undo.
- **Merged undo.** Several drags on one entity cannot be undone one by one.
- The Inspector keeps showing the old values after a drag until the entity is selected again.
