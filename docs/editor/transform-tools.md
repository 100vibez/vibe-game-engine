# Transform Tools

The transform tools change the position, rotation and scale of one entity by dragging a gizmo in the viewport. The same values can be typed or dragged in the [Inspector](user-interface.md#inspector).

## Choosing a tool

| Tool | Key | Gizmo |
|---|---|---|
| Select | Q | None |
| Move | W | Three arrows |
| Rotate | E | Three rings |
| Scale | R | Three lines that end in a small square |

The buttons are in the toolbar of the viewport. The keys work only while the pointer is over the viewport. The Move tool is active when the editor starts, and the active tool's button is highlighted.

## Using a gizmo

1. Select an entity. The gizmo appears at its position.
2. Move the pointer over a handle. The handle becomes brighter.
3. Hold the left button and drag. Release to finish.

Red is the X axis, green is Y and blue is Z.

With several entities selected, the gizmo is placed on the first one and only that entity changes.

| Tool | Handle | Effect |
|---|---|---|
| Move | An arrow | Moves the entity along that world axis |
| Rotate | A ring | Rotates the entity around that world axis, through the entity's position |
| Scale | A line or its square | Multiplies the scale value of that axis. One drag can change it by a factor between 0.1 and 10 |

A click in the viewport that does not hit a handle selects the entity under the pointer, or clears the selection.

No gizmo is shown with the Select tool, with nothing selected, or in [play mode](scene-management.md#play-pause-and-stop).

## Undo

Each drag is one undo step, recorded when the button is released. A drag that ends where it started records nothing.

## Known limitations

- **Axis handles only.** There are no handles for moving in a plane, moving freely, rotating in the screen plane or scaling all three axes at once.
- **World axes only.** The handles always point along the world axes, also for a rotated entity. The Scale tool still changes the entity's own X, Y or Z scale value, so on a rotated entity the handle does not point in the direction that grows.
- **One entity at a time.** A multi-selection cannot be transformed together.
- **Parents are ignored.** The gizmo is placed at the entity's own position values, and a child is not moved when its parent is.
- **No snapping** to a grid or to angle steps.
- **A drag cannot be cancelled.** Escape does nothing. Release the button and undo.
