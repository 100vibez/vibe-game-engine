# Entity Operations

An entity is one item in a scene. It has a name, a transform (position, rotation, scale), an enabled flag, an optional parent, tags, and components stored as JSON.

All operations act on the active scene. A new project opens its saved start scene. Use **File > New Scene** only if you want another scene. During [Play in the Viewport](projects-and-scenes.md#play-pause-and-stop), press Shift+F1 to return input to the editor and edit the active scene. With a separate game window or no game, the scene is locked until Stop.

## Creating

| Way | Result |
|---|---|
| Click **+** in the Hierarchy and choose **Empty Entity**, **Cube**, **Plane** or **Sphere** | The same objects as in the Hierarchy’s **Create** menu |
| **Entity > Create Empty** | An entity called "Empty" |
| Right click in the Hierarchy, then **Create > Empty Entity** | An entity called "New Entity" |
| Right click in the Hierarchy, then **Create > Cube**, **Plane** or **Sphere** | An entity called "Cube", "Plane" or "Sphere", with a `Mesh` of that shape and a `Material` |
| Drag a `.gltf` or `.glb` file from the Assets pane onto the viewport | See [Asset Browser](asset-browser.md#dropping-assets-into-the-viewport) |

A new entity is placed at the origin with no rotation, scale 1 and no parent. An empty entity has no components.

The viewport draws the three shapes as a game does. An empty entity has a [marker](user-interface.md#viewport).

## Selecting

| Way | Result |
|---|---|
| Click a mesh or a marker in the viewport | Selects that entity |
| Click empty space in the viewport | Clears the selection |
| Click a row in the Hierarchy | Selects that entity |
| Ctrl + click a mesh, a marker or a row (Cmd on macOS) | Adds or removes that entity |
| Shift + click a row | Selects a range |
| **Edit > Select All** or Ctrl+A | Selects every entity in the scene |

Selected entities have an orange outline or an orange marker, and their rows in the Hierarchy are highlighted. The status bar shows the name of the selected entity or the number selected.

Each scene keeps its own selection.

## Renaming

Double-click a row in the Hierarchy, or choose Rename in its context menu, or select the entity and type in the Name field of the Inspector. Enter or a click elsewhere applies the name; Escape leaves it as it was.

Spaces around the name are dropped. An empty name is refused. Two entities may have the same name.

## Changing values

Select one entity. The [Inspector](user-interface.md#inspector) changes its Enabled flag, its position, rotation and scale, its [tags](#tags), and the values of its components. The [transform tools](#transform-tools) change the transform in the viewport.

A disabled entity and the entities below it are not drawn in the viewport.

## Transform tools

The transform tools change the position, rotation and scale of the selected entities by dragging a gizmo in the viewport. The same values can be typed or dragged in the [Inspector](user-interface.md#inspector).

### Choosing a tool

| Tool | Key | Gizmo |
|---|---|---|
| Select | Q | None |
| Move | W | Three arrows |
| Rotate | E | Three rings |
| Scale | R | Three lines that end in a small square |

The buttons are in the toolbar of the viewport. The keys work only while the pointer is over the viewport. The Move tool is active when the editor starts, and the active tool's button is highlighted.

### Using a gizmo

1. Select an entity. The gizmo appears at its position.
2. Move the pointer over a handle. The handle becomes brighter.
3. Hold the left button and drag. Release to finish, or press Escape to give up the drag and put everything back.

Red is the X axis, green is Y and blue is Z.

| Tool | Handle | Effect |
|---|---|---|
| Move | An arrow | Moves the entity along that axis |
| Rotate | A ring | Rotates the entity around that axis, through the entity's position |
| Scale | A line or its square | Multiplies the scale value of that axis. One drag can change it by a factor between 0.1 and 10 |

A click in the viewport that does not hit a handle selects the entity under the pointer, or clears the selection.

No gizmo is shown with the Select tool, with nothing selected, or while the game has the input. During Play the gizmo uses the camera and entity positions reported by the running game.

Each drag is one undo step, also for several entities, recorded when the button is released. A drag that ends where it started records nothing.

#### Placing on a surface

To hang a lamp on a wall, select **Move** (W), hold **Shift** as you start dragging any arrow and drag onto the wall. The origin follows the surface under the pointer. Release Shift after starting if you like. Snapping and its modifier have no effect on this drag. Press **Escape** to cancel.

Click the pin beside snapping to cycle **Surface alignment**. Hover to check the current choice. The choice also applies to [model drops](asset-browser.md#dropping-assets-into-the-viewport).

| Choice | What turns towards the visible side of the face |
|---|---|
| Off (initial) | Nothing. The entity keeps its original rotation. |
| Up | The local +Y axis, useful for standing objects on slopes |
| Front | The local +Z axis, useful for a lamp facing out from a wall |

With several objects selected, only the one with the gizmo turns. The other roots move by the same amount. Children follow their parents. The drag ignores the objects being moved and their children. If a parent has zero scale on an axis, restore its scale before dragging.

Shift Move works in 3D outside Play. In Play and in 2D, handles work as usual. In 2D alignment has no effect.

#### In the 2D mode

In the [2D mode](user-interface.md#2d-mode) of the viewport the gizmo has only the handles of the plane. Z, the depth, does not change.

| Tool | Handle | Effect |
|---|---|---|
| Move | The arrows of X and Y | Move along that axis |
| Move | The square in the middle | Moves in the plane with the pointer |
| Rotate | The ring | Turns around Z |
| Scale | The lines of X and Y, or their squares | Multiply the scale of that axis |
| Scale | The square in the middle | Scales X and Y together: a drag to the right or up by the length of a handle doubles them |

### Snapping

With snapping on (the magnet in the viewport), a drag moves, turns and scales by whole steps. Along an axis of the world, Move puts the coordinate on the grid of the step: with 0.25 m, an entity at 0.13 goes to 0.25, 0.5 and so on. Along an axis of the entity it moves by whole steps from where it was. Rotate turns by whole steps of the angle, and Scale changes the scale by whole steps, never below one step. The steps are chosen in the menu of the step beside the magnet. Holding Ctrl (Cmd on macOS) during a drag snaps while snapping is off, and does not while it is on. The choice and the steps are not kept when the editor is closed.

### World and local axes

The handles point along the world axes. The button after the tools in the viewport, a globe while the world axes are used, makes them point along the axes of the entity instead, turned by its rotation; it then shows a cube. A second click goes back to the world axes. The choice is not kept when the editor is closed.

With Local on, Move moves the entity along its own axis, Rotate turns it around its own axis, and the Scale handle points in the direction in which the entity grows.

### Several entities

With several entities selected, the gizmo is placed on the first one, and a drag changes all of them. With Local on, the handles follow that first entity:

- Move moves each by the same distance.
- Rotate turns each by the same angle, around its own position. The entities do not turn around a common point.
- Scale multiplies the scale of each by the same factor.

A selected entity whose parent, or a parent further up, is also selected does not change, and the gizmo is not placed on it. Its values are relative to its parent, so in a game it follows the parent.

## Components

With one entity selected, **Add Component** at the end of the Inspector lists the components the entity does not have yet. The table uses the Rust type names. The Inspector separates words with spaces. For example, search for `text` and choose **Text On Screen** for `TextOnScreen`.

| Component | In a game |
|---|---|
| Camera | The view of the game |
| CameraExposure | Exposure of the camera |
| CameraLens | [Depth of field](../rendering/post-processing.md#depth-of-field): what is sharp, and how soft the rest is |
| Parallax | [Scroll a background](../rendering/sprites.md) at a different speed |
| TileLayer | Draw a layer of a [tile map](../rendering/tile-maps.md) |
| PixelArtView | Keeps pixel art sharp in the view of the camera |
| DirectionalLight | A light from one direction, such as the sun |
| PointLight | A light from one point in all directions |
| SpotLight | A light from one point in a cone |
| Skybox | The sky and its light |
| Mesh | A shape; a new one is a cube |
| Material | The colour and surface of the mesh |
| RigidBody | How physics moves the entity; a new one is `Dynamic` |
| Collider | The shape that touches other bodies; a new one is a sphere with a radius of 0.5 |
| Sprite | A picture at the entity, in the world |
| SpriteAnimation | A list of frames of a [sheet](../rendering/sheets.md) that the `Sprite` of the entity plays. The editor shows the first frame |
| TextInWorld | A text at the entity, in the world |
| TextOnScreen | A text on the screen |

After them, the menu lists the [components of the game](#components-of-the-game) of the project.

A new component has the default values of the engine, and its section appears in the Inspector. **Remove Component** in the menu of a section takes that component away, also one that the editor cannot add. Each is one undo step.

The viewport shows the effect of a light, a sky, a mesh and a material at once. It does not draw colliders, and a camera of the scene is only a marker.

### Physics

An entity that physics moves and that touches others needs both a `RigidBody` and a `Collider`. A `Collider` alone is a shape that others touch and that stays where its entity is ([Physics](../systems/physics.md)). Their values are changed in the Inspector:

| Component | Values |
|---|---|
| RigidBody | `type`, from a list: `Dynamic`, `Static`, `KinematicPositionBased` or `KinematicVelocityBased` |
| Collider | `shape`, from a list: `Box`, `Sphere`, `Capsule`, `Cylinder` or `Cone`, with a field for each size, or `ModelTriMesh` or `ModelConvexHull`, made from the model that the entity draws. `half_extents` and `half_height` are measured from the centre |
| | `sensor`, `friction`, `restitution` (from 0 to 1) and `density` |
| | `impact_events`, and `impact_threshold` in N·s (0 or more): whether contacts that start with force send an event ([Contacts that start with force](../systems/physics.md#contacts-that-start-with-force)) |

Another shape keeps the radius and the half height of the one before. A convex hull or a triangle mesh from a scene file is shown with the number of its points or triangles, which cannot be changed here. A shape made from a model is shown with its model and its mesh. The Inspector chooses the model that the entity draws; another model file or one mesh of it is written in the scene file ([Scene Format](../scenes/scene-format.md#physics)).

The Collider section also has local XYZ position in metres and XYZ rotation in degrees. Edit these fields to place the collision shape without moving the entity or its mesh. The 3D scene view shows the selected collider as a contrasting wire, including a sensor and a collider on a visible mesh. A missing or unreadable collider model is shown as a geometry problem in the Inspector, with no wire until its geometry is ready. The game picture has no editor wire.


### Components of the game

A game describes the components that it registers, and writes the descriptions into the file `Components.vtypes` in the folder of its project ([ADR-0028](../decisions/ADR-0028-game-types-in-the-editor.md)). The editor reads the file when it opens the project, and Add Component lists those components after the built-in ones. A new one has the values of a new component of the game.

```rust
use vibe_engine::advanced::serde::{Deserialize, Serialize};
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentType, EntityRef, FieldKind};

#[derive(Default, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde")]
struct PressurePlate {
    opens: Option<EntityRef>,
}
component!(PressurePlate);

let plate = ComponentType::of::<PressurePlate>("PressurePlate")
    .field("opens", FieldKind::Entity);
let game = Game::new()
    .register_component::<PressurePlate>("PressurePlate")
    .describe_component(plate);
```

The game writes the file when it is started with the variable `VIBE_WRITE_COMPONENT_TYPES`, and then ends at once:

```bash
VIBE_WRITE_COMPONENT_TYPES=<project>/Components.vtypes cargo run -p <game>
```

After changing the types, choose **Update Game Components** in **Add Component** to refresh the file. Without the file the editor offers the built-in components only; a file that it cannot read is a warning in the Console.

The Inspector shows every field of a described component, also one that the scene leaves out, with its default. A field has the control of its kind:

| Kind | Control |
|---|---|
| Number, whole number | A number field; a whole number stays whole |
| Flag | A checkbox |
| Text | A text field |
| Choice | A list of its texts, such as the variants of an enum |
| Vector | A number field for X, Y, Z and W |
| Colour | A swatch for visual, hex, byte and linear entry, with inline fields from 0 to 1 for R, G, B and optional A |
| List of numbers | A field for each number; **+** adds a number at the end, **-** removes the last |
| Entity | A list of the entities of the scene by name, and `None` |
| Asset | A list of the files of the content folders with the endings of the field, as `Content/...`. The scene gets the [identity of the asset](../rendering/basics.md#naming-an-asset-by-its-identity) |
| A value with fields | A row for each of its fields |

The value of a field of the kind Asset is the name of an asset, by path or by identity: `asset://guid/<GUID>?path=Content/...`. A game that opens the file itself gets its place from `AssetRoot::file_of`, and the path from `AssetRoot::path_of`. The assets and scenes of the engine take the name as it is.

The built-in components are described in the same way, so a light has a colour, and a text has a list of places.

## Tags

The section Tags of the Inspector shows the tags of the entity as buttons. Type a tag in **New tag** and press Enter to add it; a click on a tag removes it. A tag is added once, without spaces at its ends. A game reads the tags in the component `Tags`.

## Parents and children

The Hierarchy shows children under their parent.

- Drop on the middle of a row to make the dragged entity a child. Drop on the top or bottom edge to place it before or after that row. A line marks the insertion point.
- Drag a row onto the empty space under the rows to make it a root.
- Dragging a selected row moves every selected entity.

An entity cannot be dropped on itself or on one of its descendants. Deleting a parent deletes its children.

## Copy, paste and duplicate

| Action | How |
|---|---|
| Copy | Ctrl+C, Edit > Copy, or Copy in the Hierarchy's context menu |
| Paste | Ctrl+V, Edit > Paste, or Paste in the Hierarchy's context menu |
| Duplicate | Ctrl+D, Edit > Duplicate, or Duplicate in the Hierarchy's context menu. It copies and then pastes |

Use Cmd in place of Ctrl on macOS. **Duplicate** and **Paste** put the copy in the same place as the original. If you see only one object, check the Hierarchy for the selected row ending in ` (Copy)`. Move it with the gizmo or change **Transform > Position** in the Inspector. For example, to put a second platform two units to the right of one at the origin, set its X to `2` and press Enter.

Copy includes every child, even when only the parent is selected. Selecting a parent and its child together still copies the child once. Each entity gets a new ID. Only the top row of each copied branch gets the suffix and becomes selected. The children keep their names and stay under the new parent.

A copied branch keeps its original parent if that parent exists in the destination scene. Otherwise it appears at the top level, keeping its world position.

The copied entities are kept by the editor, not by the operating system; Copy puts only their names on the system clipboard. They are shared by all scenes, so entities can be copied from one scene to another, and are gone after a restart.

## Deleting

Press Delete or Backspace, or use Edit > Delete or Delete in the Hierarchy's context menu. All selected entities are deleted, together with their children.

## Undo and redo

Ctrl+Z undoes and Ctrl+Y or Ctrl+Shift+Z redoes. Each scene has its own history of up to 100 steps. After a click in the Assets pane the keys are for [files](asset-browser.md#undo-and-redo).

| Action | Undo steps |
|---|---|
| Create an entity | One |
| Drop a model into the viewport | One |
| Paste, duplicate | One for the whole paste |
| Delete | One for each selected entity |
| Rename | One |
| Give entities another parent | One for each entity moved |
| A change in the Inspector | One for each drag, typed value, choice or click; one for each opening of a colour picker |
| Add or remove a tag | One |
| A gizmo drag | One |
| Undo Changes Made During Play | One for all edits kept after Stop |

## Known limitations

- **Some values cannot be changed.** A value of a component that the editor knows no type of, and that is not a flag, a number, a text or a list of numbers, is shown as text. So is a value of a described component that is `null` and has no kind, or is a list that is not of numbers. The shape of a new `Mesh` is the text `Cube`, which can be changed to `Plane`; use **Create > Sphere** for a sphere.
- **The types of the game are read when the project opens.** After changing a type, choose **Add Component > Update Game Components** to run the game program and refresh the list.
- **Colliders are not drawn.** The size of a shape is seen only in its numbers.
- With several entities selected, the [Inspector](user-interface.md#inspector) shows only the components that all selected entities share.
- **A parent scaled unevenly.** Under a parent scaled differently on its axes, a rotated child is slanted, and the gizmo's Local axes are close to its axes but not exact.
- **3D axis handles.** There are no handles for moving in a plane, moving freely, rotating in the screen plane or scaling all three axes at once.
- **World axes and scale.** With the world axes, the Scale tool still changes the entity's own X, Y or Z scale value, so on a rotated entity the handle does not point in the direction that grows. Use Local for that.
- **No common pivot.** Several entities cannot be rotated or scaled around one point.
- There is no box selection in the viewport.
