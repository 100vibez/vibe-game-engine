# Transform Tools

The transform tools change the position, rotation and scale of the selected entities by dragging a gizmo in the viewport. The same values can be typed or dragged in the [Inspector](user-interface.md#inspector).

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
3. Hold the left button and drag. Release to finish, or press Escape to give up the drag and put everything back.

Red is the X axis, green is Y and blue is Z.

## World and local axes

The handles point along the world axes. The button **Local** in the toolbar, after the tools, makes them point along the axes of the entity instead, turned by its rotation. A second click goes back to the world axes. The choice is not kept when the editor is closed.

With Local on, Move moves the entity along its own axis, Rotate turns it around its own axis, and the Scale handle points in the direction in which the entity grows.

## Several entities

With several entities selected, the gizmo is placed on the first one, and a drag changes all of them. With Local on, the handles follow that first entity:

- Move moves each by the same distance.
- Rotate turns each by the same angle, around its own position. The entities do not turn around a common point.
- Scale multiplies the scale of each by the same factor.

A selected entity whose parent, or a parent further up, is also selected does not change, and the gizmo is not placed on it. Its values are relative to its parent, so in a game it follows the parent.

| Tool | Handle | Effect |
|---|---|---|
| Move | An arrow | Moves the entity along that axis |
| Rotate | A ring | Rotates the entity around that axis, through the entity's position |
| Scale | A line or its square | Multiplies the scale value of that axis. One drag can change it by a factor between 0.1 and 10 |

A click in the viewport that does not hit a handle selects the entity under the pointer, or clears the selection.

No gizmo is shown with the Select tool, with nothing selected, or in [play mode](scene-management.md#play-pause-and-stop).

## Undo

Each drag is one undo step, also for several entities, recorded when the button is released. A drag that ends where it started records nothing.

## Known limitations

- **Axis handles only.** There are no handles for moving in a plane, moving freely, rotating in the screen plane or scaling all three axes at once.
- **World axes and scale.** With the world axes, the Scale tool still changes the entity's own X, Y or Z scale value, so on a rotated entity the handle does not point in the direction that grows. Use Local for that.
- **No common pivot.** Several entities cannot be rotated or scaled around one point.
- **Parents are ignored on screen.** The gizmo is placed at the entity's own position values, and a child stays where it is drawn when its parent is moved, although it follows the parent in a game.
- **No snapping** to a grid or to angle steps.
