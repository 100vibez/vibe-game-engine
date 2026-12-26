# User Interface

From top to bottom the window has a top bar, a row of scene tabs, an area with six panes, and a status bar.

By default the panes are arranged like this:

```text
┌───────────┬────────────────────────┬───────────────────────┐
│           │        Viewport        │ Inspector │ Environment│
│ Hierarchy ├────────────────────────┤                       │
│           │   Assets │ Console     │                       │
└───────────┴────────────────────────┴───────────────────────┘
```

Assets and Console share one area as two tabs, and so do Inspector and Environment.

## Top bar

| Where | What |
|---|---|
| Left | The editor's mark and the menus |
| Middle | Play, Pause, Stop and Restart Scene, centred on the window. See [Play, Pause and Stop](projects-and-scenes.md#play-pause-and-stop) |
| Right | The name of the open project (its folder when the pointer rests on it), **Build** and **Settings** |

Play is green while you edit. While a game runs it is orange and cannot be pressed again, and the viewport has an orange frame with a tab at its top that says "Starting the game", "Playing in the game's window" or "Playing · Edits reach the game". When no game can run, the tab says "No project open" or "No game program" instead, and the Console says what to do. Only then can Play be paused: Pause is orange and the tab says "Paused · " in front of the reason. The tooltip of each button gives its key, and, when it is disabled, why. Without a project or a game program, the tooltip of Play says why no game will run and how to set one up. While the game is built and started, Play shows a spinner and a bar of the progress under it.

**Build** does what File > Build does. While the build runs it shows a spinner and a bar of the progress; a click on it opens the list of tasks of the status bar. **Settings** opens a menu with Autosave and Autosave Every, Play in a Window, Keep Edits Made During Play and Build in the Background ([Building in the background](projects-and-scenes.md#building-in-the-background)).

## Menus

An item that cannot act is shown disabled. An item with a [shortcut](keyboard-shortcuts.md) shows it at its right side.

### File

| Item | Action |
|---|---|
| New Project... | Shows the New Project dialog |
| Open Project... | Shows the project browser |
| Open Recent Project | Up to ten projects opened last, newest first, with the folder in the tooltip; a project whose folder is gone is disabled |
| Save Project | Saves every changed scene that already has a file, then the project file and the asset registry |
| Build | Builds the project into its folder `Build/`: the release program of the game, its packs and the project file. Enabled when the project names a program and no game runs. See [Build and Run](projects-and-scenes.md#build-and-run) |
| Run Build | Starts the game of the build. Enabled when the project has a build and no game runs |
| New Scene | Adds an untitled scene in a new tab, with a sun, a sky, a camera and a floor with fine surface detail. Choose **Mesh** for the material’s texture mapping to make it plain |
| New Empty Scene | Adds an untitled scene without entities in a new tab |
| Open Scene... | Opens a scene file in a new tab |
| Open Recent Scene | Up to ten scene files opened or saved last, newest first |
| Save Scene | Saves the active scene |
| Save Scene As... | Saves the active scene under a new name |
| Close Scene | Closes the active scene |
| Quit Vibe Editor (macOS), Exit (elsewhere) | Closes the editor, after asking about unsaved changes |

See [Projects and Scenes](projects-and-scenes.md) for how these behave.

### Edit

| Item | Action |
|---|---|
| Undo Changes Made During Play | Reverts the edits kept after [Stop](projects-and-scenes.md#play-pause-and-stop) before the next scene change |
| Undo, Redo | Each says what it acts on: the last step of the active scene, or [of files](asset-browser.md#undo-and-redo) after a click in the Assets pane. Disabled when there is none |
| Copy, Paste | Copy the selected entities, paste them into the active scene |
| Duplicate | Copy followed by paste. With an asset selected in the Assets pane, [a copy of the asset](asset-browser.md#duplicate) |
| Delete | Deletes the selected entities. With an asset selected in the Assets pane, asks whether to [delete the asset](asset-browser.md#delete) |
| Select All | Selects every entity in the active scene |
| Autosave | Turns [autosave](projects-and-scenes.md#autosave) on or off. Marked while it is on |
| Autosave Every | A submenu that sets the interval of autosave: 1, 5, 10 or 30 minutes. The interval in force is marked |

### Entity

| Item | Action |
|---|---|
| Create Empty | Adds an entity called "Empty" to the active scene |

See [Entity Operations](entity-operations.md).

### Window

| Item | Action |
|---|---|
| Hierarchy, Viewport, Inspector, Environment, Assets, Console | Hides the pane when it is shown, shows it when it is hidden. The item of a shown pane is marked |
| Viewport markers | Lists the markers in the current picture while editing, including those without a visible target (F8) |
| Layout | A submenu with three arrangements, see below. A choice shows every pane |
| Reset Layout | Shows every pane in the default arrangement |

The arrangements of **Window > Layout**:

| Arrangement | Panes |
|---|---|
| Standard | The default arrangement |
| Wide Viewport | The Viewport over the whole width; under it Hierarchy, the tabs Assets and Console, and the tabs Inspector and Environment |
| Debug | Hierarchy and Assets as tabs on the left, Inspector and Environment as tabs on the right; between them the Viewport above the Console, each half of the height |

The panes can be moved after a choice, and the arrangement is kept for the next start. An arrangement kept from before the Environment pane gets it as a tab beside the Inspector.

### Help

| Item | Action |
|---|---|
| About Vibe Editor | Writes the editor's version to the Console, and shows the Console if it is hidden |

## Scene tabs

There is one tab for each open scene, in the order the scenes were opened. The tab of the active scene is highlighted. A mark after the name shows that closing the scene would lose changes.

Click a tab to make its scene the active one. Click its close button to close the scene. In play mode the tabs are disabled.

## Panes

The tab of each pane shows the pane's icon and its name. The panes are set apart by narrow gaps; the line between two panes turns blue under the pointer where it can be dragged.

A pane can be dragged by its title to another place: next to another pane, or into the same area as another pane, where the two become tabs. Drag the border between two panes to resize them.

The arrangement is saved when the window closes and restored at the next start. A hidden pane gives its room to the others and comes back where it was.

## Viewport

The viewport shows the active scene from an orbit camera, drawn by the engine as a game draws it: meshes, materials, lights, shadows and the sky, with the [render settings of the project](projects-and-scenes.md#project-settings). The picture fills the pane, and its controls float over it in rounded groups.

- A grid lies on the XZ plane and reaches the horizon, with a line every metre and a brighter line every 10 metres. Where the lines of a metre would come closer together than a few pixels, they fade out and those of 10 metres take their place, and so on by tens; near the horizon the lines become an even tone. The X axis is red and the Z axis is blue. An orthographic view from the front, the back or a side has the grid across the axis it looks along, with the Y axis green.
- A selected entity has an orange outline around its mesh, also where another mesh hides it.
- An enabled entity that a game draws nothing for, and that holds nothing that a game draws, has a marker: the icon of its kind on a disc of the kind's colour, with a dark ring around it. The kind and its icon are those of the entity's row in the Hierarchy. The marker of a selected entity has an orange ring. A mesh whose file cannot be read, and a Cube, Plane or Sphere without a `Material`, has a marker too. A group of entities has none, and neither has the collider of something that is drawn: click what they hold, or their row in the Hierarchy.
- A marker is smaller further away and fades out from 35 m; in an orthographic view it only follows the zoom. Where the scene is in front of it, it is dimmed, not hidden. At the centre of a transform gizmo the marker or its whole stack is omitted.
- Nearby markers share a count badge. Click it to choose a member. Right-click it to choose whose context menu to open. Use **Window > Viewport markers** or **F8** to reach the full list, including markers that lack space beside the controls or at an edge. Locked rows are unavailable. Hidden Gizmos groups are absent.
- Up and Down move between available rows. Enter, Space or a click chooses one. Hold Ctrl (Cmd on macOS) to toggle selection. Escape or a press outside cancels.
- The **Gizmos** button beside the grid opens a menu that shows or hides the markers of lights, cameras, audio, triggers, probes and other entities, and sets the icon size (Small, Medium, Large). The choices are kept in the preferences.
- A scene without a light is lit by a light that the engine adds, as in a game. It is not part of the scene, and it is gone when the scene gets a light.
- A model file that cannot be read is named in the Console. When the GPU has no room for all entities, the Console says how many are not drawn, and so does a message at the bottom of the viewport.
- When no scene is open the viewport says "No scene is open".
- Light that bounces, temporal smoothing and adapting exposure take several pictures to settle. After a change the viewport draws until they have, for up to a few seconds, and then stops drawing.
- When the project has no render settings, or they cannot be read, the viewport draws with the engine's defaults and says so in the message at the bottom of the picture.

### Controls

At the top left:

| Control | Action |
|---|---|
| Select, Move, Rotate, Scale | Choose the [transform tool](entity-operations.md#transform-tools). The active one is blue |
| Globe or cube | The axes of the gizmo: the globe for those of the world, the cube for those of the [entity](entity-operations.md#world-and-local-axes). A click switches. The world's at the start |
| Magnet and step | Snapping on or off, and the step of the active tool; the step opens the steps of moving (0.01 to 10 m), rotating (1° to 90°) and scaling (0.01 to 1). Off at the start, with 0.25 m, 15° and 0.1. Ctrl (Cmd on macOS) during a drag does the opposite |
| Crosshair | Focus: brings the selected entities into view. Disabled with nothing selected |

At the top right:

| Control | Action |
|---|---|
| View mode | Lit, Unlit (material colours without lighting), Wireframe (triangle edges over Unlit), Depth, Shadow Cascades (when the sun casts shadows) and Overdraw |
| Projection | Perspective, Orthographic, or a view along an axis: Top, Bottom, Front, Back, Right, Left; or [2D](#2d-mode) |
| Camera speed | The speed at which the camera flies, 0.1 to 100 m/s. Not in the 2D mode |
| Grid, Statistics | Show or hide the grid (on at the start) and the statistics (off at the start) |

When the pane is too narrow for both sides, the controls of the right side are in one View menu.

Under them, the axis gizmo shows the axes of the world as the camera sees them: a click on the end of an axis looks along it from that side, a click on its centre switches between perspective and orthographic, and a drag on it orbits the camera. It is not shown in the 2D mode.

The statistics, at the bottom left, are measured while they show: the frames per second and the time between them, the entities of the scene, the draw calls and triangles of the last picture, the size of the picture in pixels, and the GPU and its backend. While they show, the editor draws frame after frame.

The play controls are in the [top bar](#top-bar).

### Camera

The camera orbits around a focus point, and can be panned and zoomed. With the right button held it flies: the pointer turns it where it stands, W, A, S and D move it forward, left, back and right, Q and E down and up, and the wheel changes its speed. The keys and mouse inputs that move it are listed in [Keyboard Shortcuts](keyboard-shortcuts.md#with-the-pointer-over-the-viewport).

In orthographic projection the picture shows as much of the scene at the focus point as perspective does, and the wheel changes how much.

Focus, with F or the Focus button, makes the centre of the selected entities the focus point, at a distance that shows all of them. It does not change the direction from which the camera looks. Reset Camera, with Home or in the context menu, puts the camera back where it is when the editor starts, 10 units from the origin. The distance to the focus point can be between 0.5 and 500 units. All scenes in 3D share one camera, and all scenes in 2D another.

### 2D mode

A scene of a 2D game is seen from the front in the 2D mode: choose **2D** at the end of the projection menu, where the pill then says "2D". Choosing Perspective, Orthographic or a view along an axis goes back to 3D. The mode is your view of the scene, not a change of it: switching does not mark the scene as changed and is not a step of undo. Each tab remembers where you were looking in both 3D and 2D. For scenes saved in the project the editor restores both views and the last mode even after a restart, using `.vibe/Saved/scene_views.json`. Camera speed is shared across tabs. A scene that you have not switched opens in the mode its file names, if any (`"editor_view": "2d"` in its `metadata`, which a game does not read), and else in 3D. It cannot be switched during Play.

- The camera is orthographic and looks along -Z, with X to the right and Y up. It does not turn or fly. Drag with the middle or the right button, or with Alt and the left button, to pan: the scene follows the pointer. The wheel zooms around the point under the pointer; Alt with the right button zooms too. Home puts it back over the origin, and F brings the selection into view. On first opening in 2D you see the plane around the active camera or the origin. An orthographic camera gives the height within the zoom range, otherwise you see about 8.3 units. The first switch from 3D to 2D starts at your current focus and zoom.
- The grid lies in the plane of X and Y, with the X axis red and the Y axis green.
- The 3D camera waits as it was: going back to 3D shows the scene from where you left it. The first time, the 2D camera starts in front of the point the 3D camera looked at.
- A model dropped from the Assets pane lands on the plane Z = 0 under the pointer.
- The [gizmo](entity-operations.md#in-the-2d-mode) has the handles of the plane.

The camera stands 20 units in front of the distance it shows, as in the orthographic views, so what is more than about 20 units in front of Z = 0 can be cut off when you zoom in close.

### Selecting

A click on a mesh or a marker selects that entity only, and a click on empty space clears the selection. Ctrl + click adds an entity to the selection or removes it; see [Keyboard Shortcuts](keyboard-shortcuts.md#mouse).

A right click opens the context menu. On an entity that is not selected it selects that entity first.

| Where | Items of the context menu |
|---|---|
| An entity | Create, Duplicate, Copy, Paste, Delete, Focus on Selection, Reset Camera |
| Empty space | Create, Paste, Focus on Selection, Reset Camera |

A click with Alt held does not select. The click follows the shape of the mesh as it is drawn. A sprite is selected anywhere in its rectangle, also where its picture is transparent; where sprites overlap, the one drawn in front is selected. A selected sprite is marked by its rectangle in orange. A disabled entity, and an entity below one, cannot be selected in the viewport. The contents of an instance of another scene cannot be selected; the entity of the instance has a marker.

## Hierarchy

The Hierarchy lists the entities of the active scene as a tree. Children are shown under their parent, and the caret of a row shows or hides them. Each row has the icon of the entity's kind, taken from its components (camera, light, sky, character, trigger, instance of a scene, mesh, component of the game, collider, empty); a disabled entity is dimmed. The clicks, drags and keys of the Hierarchy are listed in [Keyboard Shortcuts](keyboard-shortcuts.md#mouse).

The header has a search, which shows the entities whose name holds the text with their parents, and an Add button with the Create menu. A model dropped from Assets on the Hierarchy is added at the origin.

At the right of a row under the pointer or selected are the eye and the lock. The eye hides the entity, and what is under it, in the viewport; the lock keeps a click in the viewport from selecting it. Both change only the editor's view: they are not saved, are no step of undo and do not reach the game ([ADR-0053](../decisions/ADR-0053-hidden-and-locked-in-the-viewport.md)). A row whose entity, or a parent of it, is hidden or locked always shows the eye or the lock.

A right click on a row that is not selected selects it first.

| Where | Items of the context menu |
|---|---|
| A row | Create, Rename, Duplicate, Copy, Paste, Delete |
| The empty space | Create, Paste |

Create offers Empty Entity, Cube, Plane and Sphere.

## Inspector

The Inspector shows the selected entity, and its values can be changed there:

| Section | Values |
|---|---|
| Header | Enabled, the icon of the kind of the entity, its name; under it the kind (the id in its tooltip) and the tags as chips, each with a button that removes it, and **+ Add tag**. See [Tags](entity-operations.md#tags) |
| **Search properties** | Shows only the rows whose name has the text, and every row of a section whose name has it |
| Transform | Position, Rotation as X, Y and Z angles in degrees, Scale |
| One section for each component, in alphabetical order | A header bar with the icon and name of the component and a menu: **Reset**, **Copy Values**, **Paste Values**, **Remove Component**. Then a row for each value |
| **Add Component** | A list of the components that the entity does not have, with a search field, by origin: Engine, Game. Under it, **Update Game Components** runs the game's program so that the list knows the game's components as they are now. See [Components](entity-operations.md#components) |

- A number is changed by dragging its field sideways, or by clicking it and typing. Enter or a click elsewhere applies a typed value; Escape leaves the value as it was. A drag changes a number by about a hundredth of its value per point, so that a fog density of 0.01 and a sun of 100 000 lux both change at a useful rate; a number at zero changes by a hundredth of its unit per point, an angle by half a degree and a part of a colour by 0.01. Hold Shift for a drag ten times slower, and Ctrl (Cmd on macOS) for one ten times faster.
- A flag is a checkbox, a text is a text field, and a list of numbers is a row of number fields. A component whose type the engine or the game describes has a control for the kind of each field, such as a list of choices, a colour or an entity of the scene ([Components of the game](entity-operations.md#components-of-the-game)). Any other value is shown as text and cannot be changed. The kind of a `RigidBody` and the shape of a `Collider` are lists to choose from ([Physics](entity-operations.md#physics)).
- Names are written as words ("Emissive Intensity"), in a column of the same width in every section; dragging the edge of the column makes it wider or narrower everywhere. A long name is cut short; the whole name is shown when the pointer is over it.
- A vector is one row of fields with the letters X, Y and Z on strips of the axis colours; dragging a letter, or the name of a number, changes the number. Numbers line up before a fixed unit column in the Inspector and Environment. Values of 1,000 or more in magnitude display as whole numbers. Hover for the stored value. An ellipsis means the value cannot fit without losing a leading digit or rounding to zero.
- Click a colour swatch to choose a hue, saturation and brightness or enter hex, sRGB bytes or linear values. Six hex digits leave opacity alone. For RGBA, two more digits set opacity. Alpha is linear and changing it to zero preserves RGB. For colours outside the byte range, edit the linear parts first. Press Enter to apply or Escape to discard pending text. One opening is one undo step, including for several selected entities.
- A value that differs from the default of its type has a blue dot before its name; **Reset to Default** in the menu of the name puts it back.
- Each change is one undo step. One drag is one step, however long it lasts.

A selected asset shows its name, kind, path and read-only details, even with no scene open. See [Asset Browser](asset-browser.md).

With nothing selected the pane says "Nothing selected" and how to select an entity. With several entities selected it says how many, and shows the transform and the components that they all have: a value in which they differ shows "—", and a value set there is set on each of them, as one undo step (ADR-0066).

During [Play in the Viewport](projects-and-scenes.md#play-pause-and-stop) the fields stay editable. With a separate game window or no game, they are disabled during Play.

## Environment

The Environment pane shows the light and the air of the active scene, whatever is selected (REQ-EDITOR-270):

| Section | Values | Where it is kept |
|---|---|---|
| Sky | Picture and Intensity (×). With a picture, also Illuminance (lux) and Rotation (°) | The `Skybox` of the first entity that has one |
| Sun | Elevation and Azimuth (°) of where the sun stands, Illuminance (lux), Color, Shadows | The first directional light that casts shadows |
| Ambient Light | Color, Intensity (cd/m²) | The scene's `AmbientLight` setting |
| Fog | Enabled, Falloff, Density (/m) or Start and End (m), Color, Height Falloff (/m), Base Height (m) | The scene's `FogSettings` setting |
| Exposure | EV100 | The `CameraExposure` of the active camera |
| Bloom | Strength (%), Width (% of the height of the picture) | The scene's `SceneBloom` setting. It shows where the project has [bloom](../rendering/post-processing.md#bloom) on |
| Color Grading | Temperature (K), Tint, Contrast and Saturation, each with a slider; Shadows, Midtones and Highlights as colors; and Tone Curve: As the project, None, Reinhard, ACES, Filmic or AgX | The scene's `SceneGrade` setting ([what each does](../rendering/post-processing.md#colour-grading); [the tone curve](../rendering/post-processing.md#the-tone-curve-of-a-scene)) |
| Film | Grain, Grain Size and Vignette, each with a slider; Dithering: As the project, Off, Still or New each frame; and Sharpening: As the project, or Own with a Sharpness | The scene's `SceneFilm` setting ([what each does](../rendering/post-processing.md#film-grain-and-vignette); [dithering](../rendering/post-processing.md#dithering); [sharpness](../rendering/post-processing.md#sharpness)) |
| Bounced Light | Largest Step, Rounds Before Picture | The scene's `SceneBouncedLight` setting ([what it does](../rendering/ibl.md#how-fast-bounced-light-changes)) |
| Smoothing | Keep Thin Things | The scene's `SceneSmoothing` setting, in place of the project's "Keep thin things" ([what it does](../rendering/post-processing.md#anti-aliasing)). A line under it says so when the smoothing of the project is not temporal, as it then has no effect |
| Bodies of Lamps | The glowing bodies that count as the bulb of a lamp, and why | Found by the engine ([the rule](../rendering/ibl.md#surfaces-that-glow)). `GlowOfLamp` on a body changes it |

- Without a picture, **Physical sky** follows the Sun. Intensity scales the sky and its light. If the scene has only local lamps the sky is dark. With neither a sun nor local lamps, the renderer supplies a faint sun of π lux. At EV100 15 it can look nearly black.
- The fields are those of the Inspector, and each change is one undo step. During Play in the Viewport a change reaches the game.
- The ends of the Temperature and Tint sliders have the color that the picture goes towards. A number can be typed beyond the ends of its slider.
- The bar of a section names the entity that holds it; a click on the name selects the entity.
- The azimuth is measured from the middle of the sky's picture (-Z) towards +X. Elevation 90 is straight above.
- A section that the scene lacks says what the scene does without it and offers to add it: **Add Sky**, **Add Sun** (as File > New Scene makes them), **Add Ambient Light**, **Add Fog** (a haze that is on: exponential, 0.01 per metre), **Add Exposure** (on the active camera), **Add Bloom** (with the default strength and width), **Add Color Grading** and **Add Film Grain and Vignette** (which change nothing until you set a value). A setting goes to the entity that holds another setting, or else to a new entity called "Environment". Each addition is one undo step (REQ-EDITOR-271).
- Without an open scene the pane says "No scene open".

### Align the sun with the sky picture

In **Environment**, open **Sky** or **Sun**. The same buttons appear in the Inspector of the sky and sun the scene uses. Once the editor has read the HDR picture, choose which part of the scene to keep in place (REQ-EDITOR-287).

- **Set Sun from Sky** keeps the sky in place and points the light from the bright disc in the picture. Use it when the shadows point the wrong way.
- **Turn Sky to Sun** keeps the shadows in place and turns the picture to match the light’s bearing. Turning cannot change elevation. A reading of `Sky elevation minus sun elevation: -5.0°` means the disc is five degrees lower than the light.

Each action is one undo step. The two stay independent afterwards. If a button is disabled, read the reason below it. A sky with no distinct bright disc or two competing bright spots cannot give a single direction.

## Assets

See [Asset Browser](asset-browser.md).

## Console

The Console lists the messages of the editor, one line each, as `[INFO]`, `[WARN]` or `[ERROR]` and the text: scenes created, opened, saved and closed, projects opened, and errors from those actions. It keeps the last 1000 messages.

- The **Info**, **Warn** and **Error** buttons each show or hide the lines of their level, and show how many lines of that level are kept.
- The search field shows only the lines whose message contains the text. Upper and lower case are treated the same.
- **Clear** empties the list.

While the list is scrolled to its end it follows new lines.

Most diagnostic output does not appear here. It goes to the terminal that the editor was started from.

## Status bar

From the left:

| Field | Content |
|---|---|
| Last message | The last line of the Console, with the icon of its level; a click shows the Console |
| Tasks | While work runs (Play, Build, Run Build, Write Component Types, the build in the background, the pictures of the assets, an import, a long save): a spinner, the stage, what it works on (for an import, the file it copies), the units, a bar, the time and Cancel. The bar of an import follows the bytes copied, while its units count the files. With several, the first and `<n> tasks`; a click lists them all. See [While the game is built and started](projects-and-scenes.md#while-the-game-is-built-and-started) |
| Selection | "none", the name of the selected entity, or the number of selected entities |
| Entities | Number of entities in the active scene |
| Camera | Camera position |
| Bell | The notifications of the session; a dot marks a warning or an error not yet seen |

## Notifications

How work ended is said in a toast at the bottom right, above the status bar: the icon of its state, a title, one line, sometimes a link such as **Show in Console** or **Show in folder**, and a close button. A toast of success closes by itself after five seconds (not while the pointer is over it); a warning or an error stays until it is closed, and is a line of the Console too. The bell at the right end of the status bar lists every toast of the session, the newest first; **Clear** forgets them. No long work opens a dialog that blocks the editor.

## Look

The editor has one dark theme. Its text is Inter in three weights, and JetBrains Mono for monospace text; its icons are Phosphor. A button or field shows when it is under the pointer, pressed, focused (a blue ring, when the keyboard moved the focus to it), selected or disabled. Text meets a contrast of 4.5:1 with what it is drawn on.

## Window title

The title is `Vibe Editor - <project> - <scene>`. A part that does not exist is left out. The scene name is followed by `*` while closing the scene would lose changes.

## Known limitations

- A pane cannot be detached into a window of its own.
- Which panes are hidden is not saved: at the next start every pane is shown.
- Which entities are hidden or locked in the viewport is forgotten when the scene is closed.
- The Console shows no time for a message.
- The viewport has the limits listed in the [overview](overview.md#the-viewport).
