# Entity Operations

An entity is one item in a scene. It has a name, a transform (position, rotation, scale), an enabled flag, an optional parent, and components stored as JSON.

All operations act on the active scene. One must be open: use File > New Scene first. In [play mode](scene-management.md#play-pause-and-stop) the scene cannot be changed.

## Creating

| Way | Result |
|---|---|
| **Entity > Create Empty** | An entity called "Empty" |
| Right click in the Hierarchy, then **Create > Empty Entity** | An entity called "New Entity" |
| Right click in the Hierarchy, then **Create > Cube**, **Plane** or **Sphere** | An entity called "Cube", "Plane" or "Sphere", with a `Mesh` of that shape and a `Material` |
| Drag a `.gltf` or `.glb` file from the Assets pane onto the viewport | See [Asset Browser](asset-browser.md#dropping-assets-into-the-viewport) |

A new entity is placed at the origin with no rotation, scale 1 and no parent. An empty entity has no components.

A game draws the three shapes as they are named. In the viewport of the editor every entity is a cube, in the colour of its material: white for the cube and the sphere, grey for the plane.

## Selecting

| Way | Result |
|---|---|
| Click a cube in the viewport | Selects that entity |
| Click empty space in the viewport | Clears the selection |
| Click a row in the Hierarchy | Selects that entity |
| Ctrl + click a cube or a row (Cmd on macOS) | Adds or removes that entity |
| Shift + click a row | Selects a range |
| **Edit > Select All** or Ctrl+A | Selects every entity in the scene |

Selected entities are drawn brighter, and their rows in the Hierarchy are highlighted. The status bar shows the name of the selected entity or the number selected.

Each scene keeps its own selection.

## Renaming

Double-click a row in the Hierarchy, or choose Rename in its context menu, or select the entity and type in the Name field of the Inspector. Enter or a click elsewhere applies the name; Escape leaves it as it was.

Spaces around the name are dropped. An empty name is refused. Two entities may have the same name.

## Changing values

Select one entity. The [Inspector](user-interface.md#inspector) changes its Enabled flag, its position, rotation and scale, and the values of its components. The [transform tools](transform-tools.md) change the transform in the viewport.

A disabled entity is not drawn in the viewport.

## Components

With one entity selected, **Add Component** at the end of the Inspector lists the components the entity does not have yet:

| Component | In a game |
|---|---|
| Camera | The view of the game |
| DirectionalLight | A light from one direction, such as the sun |
| PointLight | A light from one point in all directions |
| SpotLight | A light from one point in a cone |
| Skybox | The sky and its light |
| Mesh | A shape; a new one is a cube |
| Material | The colour and surface of the mesh |

A new component has the default values of the engine, and its section appears in the Inspector. **Remove** in a section takes that component away, also one that the editor cannot add. Each is one undo step.

The viewport draws no lights, cameras or sky, so adding one changes nothing there; a game shows it.

## Parents and children

The Hierarchy shows children under their parent.

- Drag a row onto another row to make the entity a child of that entity.
- Drag a row onto the empty space under the rows to make it a root.
- Dragging a selected row moves every selected entity.

An entity cannot be dropped on itself or on one of its descendants. Deleting a parent deletes its children.

## Copy, paste and duplicate

| Action | How |
|---|---|
| Copy | Ctrl+C, Edit > Copy, or Copy in the Hierarchy's context menu |
| Paste | Ctrl+V, Edit > Paste, or Paste in the Hierarchy's context menu |
| Duplicate | Ctrl+D, Edit > Duplicate, or Duplicate in the Hierarchy's context menu. It copies and then pastes |

Pasted entities get new ids and " (Copy)" after the name. They are moved one unit along X and one unit along Z, and become the selection.

A pasted entity keeps its parent only if the parent was copied with it. Otherwise it has no parent. Children are not copied unless they are selected too.

The copied entities are kept by the editor, not by the operating system; Copy puts only their names on the system clipboard. They are shared by all scenes, so entities can be copied from one scene to another, and are gone after a restart.

## Deleting

Press Delete or Backspace, or use Edit > Delete or Delete in the Hierarchy's context menu. All selected entities are deleted, together with their children.

## Undo and redo

Ctrl+Z undoes and Ctrl+Y or Ctrl+Shift+Z redoes. Each scene has its own history of up to 100 steps.

| Action | Undo steps |
|---|---|
| Create an entity | One |
| Drop a model into the viewport | One |
| Paste, duplicate | One for the whole paste |
| Delete | One for each selected entity |
| Rename | One |
| Give entities another parent | One for each entity moved |
| A change in the Inspector | One for each drag or typed value |
| A gizmo drag | One |
| Play and Stop | None |

## Known limitations

- **Some values cannot be changed.** A value of a component that is not a flag, a number, a text or a list of numbers is shown as text. A new `Mesh` is a cube and stays one; use **Create > Plane** or **Sphere** for the other shapes.
- **No physics components.** A game reads `RigidBody` and `Collider` from a scene, but the Inspector does not offer them yet.
- **The Inspector changes one entity.** Several selected entities can be changed together only with a [gizmo](transform-tools.md#several-entities).
- **Parents are ignored in the viewport.** A child is drawn, picked and moved at its own position values, as if it had no parent. Moving a parent does not move its children on screen.
- **Only the first 256 entities are drawn.** Disabled entities among the first 256 use up places. The rest can still be selected in the Hierarchy.
- The order of entities under one parent cannot be changed.
- There is no box selection in the viewport.
