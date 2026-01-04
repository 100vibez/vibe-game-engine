# User Interface

The Vibe Editor interface is designed for efficient 3D scene editing with a professional, dark-themed appearance similar to modern game engines and IDEs.

## Layout Overview

The editor uses a flexible, resizable panel layout. All panel dividers can be dragged to resize panels to your preference.

```
┌─────────────────────────────────────────────────────────────────────────┐
│                              TOOLBAR                                     │
│  [New][Open][Save] | Scene: name | [Sel][Move][Rot][Scl] | [▶][⏸][⏹]  │
├───────────────┬─────────────────────────────────────────┬───────────────┤
│               │                                         │               │
│   HIERARCHY   │                                         │   INSPECTOR   │
│   (resizable) ◄──────────    VIEWPORT    ──────────────►   (resizable) │
│               │           (flexible width)              │               │
│   Entity tree │                                         │  Properties   │
│   with scene  │    3D view with grid, entities,        │  for selected │
│   structure   │    gizmos, and camera controls          │  entity       │
│               │                                         │               │
├───────────────┤                                         │               │
│       ▲       ├─────────────────────────────────────────┤               │
│       │       │              CONSOLE                    │               │
│    ASSETS     │             (resizable)                 │               │
│       │       │                                         │               │
│       ▼       │    Log messages and output              │               │
│  File browser │                                         │               │
├───────────────┴─────────────────────────────────────────┴───────────────┤
│  STATUS BAR: Selection | Entity Count | Camera Position | FPS           │
└─────────────────────────────────────────────────────────────────────────┘

◄──► Horizontal splitter (drag left/right to resize)
 ▲
 │   Vertical splitter (drag up/down to resize)
 ▼
```

### Resizing Panels

All panels can be resized by dragging the splitter bars between them:

| Splitter | Panels Affected | Cursor |
|----------|-----------------|--------|
| Left vertical | Hierarchy ↔ Viewport | ↔ (horizontal resize) |
| Right vertical | Viewport ↔ Inspector | ↔ (horizontal resize) |
| Left horizontal | Hierarchy ↔ Assets | ↕ (vertical resize) |
| Center horizontal | Viewport ↔ Console | ↕ (vertical resize) |

The cursor changes to a resize arrow when hovering over a splitter, indicating it can be dragged.

---

## Toolbar

The toolbar provides quick access to common operations:

### File Operations

| Button | Action | Shortcut |
|--------|--------|----------|
| **New** | Create a new empty scene | Ctrl+N |
| **Open** | Open an existing scene file | Ctrl+O |
| **Save** | Save the current scene | Ctrl+S |

### Scene Indicator

Shows the current scene name:
- `Scene: (none)` - No scene loaded
- `Scene: Level1 *` - Scene "Level1" with unsaved changes

### Tool Selection

| Button | Mode | Shortcut | Description |
|--------|------|----------|-------------|
| **Sel** | Select | Q | Selection only, no gizmo |
| **Move** | Translate | W | Show translation gizmo (arrows) |
| **Rot** | Rotate | E | Show rotation gizmo (circles) |
| **Scl** | Scale | R | Show scale gizmo (boxes) |

The active tool button is highlighted in blue.

### Play Controls

| Button | Action | Shortcut | Description |
|--------|--------|----------|-------------|
| **Play** | Start play mode | Space | Run the scene |
| **Pause** | Pause execution | P | Pause/resume |
| **Stop** | Stop play mode | Space | Return to edit mode |

### Play State Indicator

Shows the current mode:
- `[Edit Mode]` - Normal editing
- `[Playing]` - Scene is running (green)
- `[Paused]` - Execution paused (yellow)

---

## Hierarchy Panel

The Hierarchy panel displays all entities in the scene as a tree structure.

### Features

| Feature | Description |
|---------|-------------|
| **Tree View** | Hierarchical display with expand/collapse |
| **Selection** | Click to select entity |
| **Parent-Child** | Indentation shows relationships |

### Interaction

| Action | Effect |
|--------|--------|
| **Click** | Select entity |
| **Click arrow** | Expand/collapse children |

### Visual Indicators

```
▼ Scene Root
  ├── Player         ← Selected (highlighted)
  │   └── Camera
  ├── Ground
  └── ▶ Enemies      ← Collapsed group
```

---

## Asset Browser

The Asset Browser displays project files for easy access.

### Location

Below the Hierarchy panel in the left sidebar.

### Features

| Feature | Description |
|---------|-------------|
| **Folder Tree** | Navigate project directories |
| **File List** | View files in current folder |
| **Search** | Filter by filename |
| **Type Filter** | Filter by asset type |

### Supported Asset Types

| Type | Extensions | Icon |
|------|------------|------|
| GLTF Model | `.gltf`, `.glb` | Cube |
| Texture | `.png`, `.jpg` | Image |
| Scene | `.scene.json` | Document |
| Folder | - | Folder |

### Interaction

| Action | Effect |
|--------|--------|
| **Click folder** | Expand/collapse |
| **Click file** | Select file |
| **Double-click** | Open file (scenes) |

---

## Viewport

The 3D viewport is the main editing area where you visualize and manipulate your scene.

### Display Elements

| Element | Description |
|---------|-------------|
| **Grid** | XZ plane reference grid |
| **Axis Lines** | Colored X (red), Y (green), Z (blue) axes |
| **Entities** | Rendered scene objects |
| **Gizmo** | Transform manipulation handles |
| **Tool Indicator** | Current tool name in top-left |

### Camera Controls

| Control | Action |
|---------|--------|
| **Right-drag** | Orbit camera around focus point |
| **Middle-drag** | Pan camera |
| **Scroll** | Zoom in/out |
| **F** | Focus on selected entity |

### Gizmo Display

The gizmo appears when an entity is selected and a transform tool is active:

```
Translate (W)        Rotate (E)          Scale (R)
    ↑ Y                  ○                  ■─Y
    │              ○         ○           ■
    └──→ X              ○              X─■
   ╱                                    ╲
  Z                                      Z
```

### Picking

- **Click** on an entity to select it
- **Click** empty space to deselect

---

## Inspector Panel

The Inspector panel shows properties of the selected entity.

### Sections

#### Entity Section

| Property | Type | Description |
|----------|------|-------------|
| **Name** | Text | Entity display name (editable) |
| **Enabled** | Boolean | Whether entity is active |

#### Transform Section

| Property | Type | Description |
|----------|------|-------------|
| **Position** | Vec3 | World position (X, Y, Z) |
| **Rotation** | Vec3 | Euler angles in degrees |
| **Scale** | Vec3 | Scale factors |

#### Components Section

Additional components attached to the entity are displayed with their properties.

### Editing Properties

| Action | Effect |
|--------|--------|
| **Click field** | Focus for editing |
| **Type value** | Update property |
| **Tab** | Move to next field |
| **Enter** | Confirm change |

---

## Console Panel

The Console panel displays log messages and system output.

### Location

Below the viewport in the center area.

### Message Types

| Type | Color | Description |
|------|-------|-------------|
| **Info** | White | General information |
| **Debug** | Gray | Debug output |
| **Warning** | Yellow | Potential issues |
| **Error** | Red | Errors and failures |

---

## Status Bar

The status bar at the bottom shows real-time information.

### Sections

| Section | Content | Example |
|---------|---------|---------|
| **Selection** | Selected entity name | `Selected: Player` |
| **Entity Count** | Total entities in scene | `Entities: 15` |
| **Camera** | Camera position | `Cam: (0.0, 5.0, 10.0)` |
| **Performance** | Frame time and FPS | `16.7ms (60 FPS)` |

---

## Color Scheme

The editor uses a professional dark theme:

| Element | Color | Hex |
|---------|-------|-----|
| **Panel Background** | Dark Gray | `#252526` |
| **Header Background** | Medium Gray | `#333333` |
| **Toolbar Background** | Dark Gray | `#2d2d2d` |
| **Border** | Gray | `#3c3c3c` |
| **Active Tool** | Blue | `#0078d4` |
| **Text** | White | `#ffffff` |
| **Muted Text** | Light Gray | `#858585` |

---

*Last Updated: January 2026*
