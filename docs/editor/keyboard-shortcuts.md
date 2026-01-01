# Keyboard Shortcuts

This page provides a comprehensive reference of all keyboard shortcuts available in the Vibe Editor.

## Quick Reference Card

```
┌─────────────────────────────────────────────────────────────────┐
│                    VIBE EDITOR SHORTCUTS                         │
├─────────────────────────────────────────────────────────────────┤
│  TOOLS           │  EDIT             │  VIEW                    │
│  Q - Select      │  Ctrl+Z - Undo    │  F - Focus on selection  │
│  W - Translate   │  Ctrl+Y - Redo    │  Right-drag - Orbit      │
│  E - Rotate      │  Del - Delete     │  Middle-drag - Pan       │
│  R - Scale       │                   │  Scroll - Zoom           │
├─────────────────────────────────────────────────────────────────┤
│  PLAY MODE       │  SCENE            │  ENTITIES                │
│  Space - Toggle  │  N - New scene    │  N - New entity          │
│  P - Pause       │  T - Test scene   │  Delete - Delete entity  │
└─────────────────────────────────────────────────────────────────┘
```

---

## Tool Selection

These shortcuts change the active transform tool:

| Shortcut | Tool | Description |
|----------|------|-------------|
| **Q** | Select | Selection only, no gizmo displayed |
| **W** | Translate | Move gizmo with XYZ arrows |
| **E** | Rotate | Rotation gizmo with circular handles |
| **R** | Scale | Scale gizmo with box handles |

### Tool Behavior

- The current tool is indicated in the viewport's top-left corner
- The toolbar button for the active tool is highlighted in blue
- Tool shortcuts work regardless of which panel has focus

---

## Edit Operations

### Undo/Redo

| Shortcut | macOS | Action |
|----------|-------|--------|
| **Ctrl+Z** | **Cmd+Z** | Undo last operation |
| **Ctrl+Y** | **Cmd+Shift+Z** | Redo last undone operation |

Supported undo operations:
- Transform changes (position, rotation, scale)
- Entity creation
- Entity deletion
- Entity rename
- Property changes

### Entity Operations

| Shortcut | Action |
|----------|--------|
| **Delete** | Delete selected entity (undoable) |
| **N** | Create new entity |

---

## Camera Navigation

### Mouse Controls

| Control | Action |
|---------|--------|
| **Right-click + drag** | Orbit camera around focus point |
| **Middle-click + drag** | Pan camera |
| **Scroll wheel** | Zoom in/out |
| **Left-click** | Select entity / click UI |

### Keyboard Controls

| Shortcut | Action |
|----------|--------|
| **F** | Focus camera on selected entity |

### Focus Behavior

When you press **F** with an entity selected:
1. Camera centers on the entity's position
2. Orbit pivot moves to the entity
3. Zoom adjusts to frame the entity

---

## Play Mode

| Shortcut | Action | State Change |
|----------|--------|--------------|
| **Space** | Toggle play mode | Edit ↔ Play |
| **P** | Pause/Resume | Play ↔ Paused |

### Play Mode States

| State | Description | Indicator |
|-------|-------------|-----------|
| **Edit Mode** | Normal editing | `[Edit Mode]` |
| **Playing** | Scene running | `[Playing]` (green) |
| **Paused** | Execution frozen | `[Paused]` (yellow) |

### Play Mode Workflow

```
Edit Mode ──Space──> Playing
              │
              P (pause)
              │
              v
           Paused ──P──> Playing
              │
           Space
              │
              v
         Edit Mode
```

---

## Scene Operations

| Shortcut | Action |
|----------|--------|
| **N** | New scene (clears current) |
| **T** | Load test scene (development) |

### File Operations (Toolbar)

| Button | Shortcut | Action |
|--------|----------|--------|
| New | - | Create new empty scene |
| Open | - | Open scene file dialog |
| Save | - | Save current scene |

---

## Gizmo Interaction

When a transform tool is active and an entity is selected:

### Translate Gizmo (W)

| Interaction | Action |
|-------------|--------|
| **Drag X arrow** | Move along X axis (red) |
| **Drag Y arrow** | Move along Y axis (green) |
| **Drag Z arrow** | Move along Z axis (blue) |
| **Drag plane** | Move in XY, XZ, or YZ plane |
| **Drag center** | Free movement |

### Rotate Gizmo (E)

| Interaction | Action |
|-------------|--------|
| **Drag X ring** | Rotate around X axis (red) |
| **Drag Y ring** | Rotate around Y axis (green) |
| **Drag Z ring** | Rotate around Z axis (blue) |
| **Drag outer ring** | Rotate in screen plane |

### Scale Gizmo (R)

| Interaction | Action |
|-------------|--------|
| **Drag X handle** | Scale along X axis |
| **Drag Y handle** | Scale along Y axis |
| **Drag Z handle** | Scale along Z axis |
| **Drag center** | Uniform scale |

---

## Panel Navigation

### Hierarchy Panel

| Interaction | Action |
|-------------|--------|
| **Click item** | Select entity |
| **Click arrow** | Expand/collapse |

### Inspector Panel

| Interaction | Action |
|-------------|--------|
| **Click field** | Edit property |
| **Tab** | Next field |
| **Shift+Tab** | Previous field |
| **Enter** | Confirm edit |
| **Escape** | Cancel edit |

### Asset Browser

| Interaction | Action |
|-------------|--------|
| **Click folder** | Expand/collapse |
| **Click file** | Select file |
| **Double-click** | Open (scenes) |

---

## Modifier Keys

| Modifier | Platform | Common Uses |
|----------|----------|-------------|
| **Ctrl** | Windows/Linux | Undo, Redo |
| **Cmd** | macOS | Undo, Redo |
| **Shift** | All | Combined with Cmd for Redo on macOS |

---

## Customization

Currently, keyboard shortcuts are fixed and cannot be customized. Custom keybinding support is planned for a future release.

---

## Shortcut Summary Table

| Category | Shortcut | Action |
|----------|----------|--------|
| **Tools** | Q | Select mode |
| | W | Translate mode |
| | E | Rotate mode |
| | R | Scale mode |
| **Edit** | Ctrl/Cmd+Z | Undo |
| | Ctrl+Y / Cmd+Shift+Z | Redo |
| | Delete | Delete entity |
| **View** | F | Focus on selection |
| **Scene** | N | New scene/entity |
| | T | Test scene |
| **Play** | Space | Toggle play mode |
| | P | Pause/resume |

---

*Last Updated: January 2026*
