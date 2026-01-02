# Transform Tools

This guide covers the transform gizmos and tools for manipulating entity positions, rotations, and scales in the Vibe Editor.

## Tool Modes Overview

The editor provides four tool modes for manipulating entities:

| Tool | Key | Gizmo | Description |
|------|-----|-------|-------------|
| **Select** | Q | None | Selection only |
| **Translate** | W | Arrows | Move entities |
| **Rotate** | E | Rings | Rotate entities |
| **Scale** | R | Boxes | Resize entities |

---

## Selecting a Tool

### Keyboard (Recommended)

Press the corresponding key:
- **Q** for Select
- **W** for Translate
- **E** for Rotate
- **R** for Scale

### Toolbar

Click the tool buttons in the toolbar:
- **Sel** - Select mode
- **Move** - Translate mode
- **Rot** - Rotate mode
- **Scl** - Scale mode

The active tool is highlighted in blue.

### Tool Indicator

The current tool is shown in the viewport's top-left corner:
```
Move (W)
```

---

## Select Tool (Q)

The Select tool allows you to select entities without showing a gizmo.

### When to Use

- Selecting multiple entities (future)
- Viewing entities without visual clutter
- When you only need to inspect properties

### Behavior

- Click entities to select them
- No gizmo is displayed
- Transform editing is only via Inspector

---

## Translate Tool (W)

The Translate tool moves entities in 3D space.

### Gizmo Appearance

```
        Y (green)
        ↑
        │
        │
        └──────→ X (red)
       ╱
      ╱
     Z (blue)
```

### Axis Handles

| Handle | Color | Action |
|--------|-------|--------|
| **X Arrow** | Red | Move along X axis |
| **Y Arrow** | Green | Move along Y axis |
| **Z Arrow** | Blue | Move along Z axis |

### Plane Handles

| Handle | Colors | Action |
|--------|--------|--------|
| **XY Plane** | Red+Green | Move in XY plane |
| **XZ Plane** | Red+Blue | Move in XZ plane |
| **YZ Plane** | Green+Blue | Move in YZ plane |

### Center Handle

- **Center sphere**: Free movement in camera plane

### Usage

1. Select an entity
2. Press **W** for translate mode
3. Click and drag an axis arrow
4. Release to confirm position

### Tips

- Drag arrows for precise single-axis movement
- Use plane handles for 2D positioning
- Hold while dragging for snapping (future)

---

## Rotate Tool (E)

The Rotate tool rotates entities around their pivot point.

### Gizmo Appearance

```
        ╭──────╮
      ╱         ╲
     │     +     │
      ╲         ╱
        ╰──────╯
```

Circular rings around each axis.

### Axis Rings

| Ring | Color | Action |
|------|-------|--------|
| **X Ring** | Red | Rotate around X axis |
| **Y Ring** | Green | Rotate around Y axis |
| **Z Ring** | Blue | Rotate around Z axis |

### Outer Ring

| Ring | Action |
|------|--------|
| **Screen Ring** | Rotate in screen space |

### Usage

1. Select an entity
2. Press **E** for rotate mode
3. Click and drag a rotation ring
4. Release to confirm rotation

### Tips

- Drag inner rings for axis-aligned rotation
- Use outer ring for intuitive screen-space rotation
- Rotation values shown in Inspector are Euler angles (degrees)

### Understanding Rotation

| Property | Range | Notes |
|----------|-------|-------|
| **X Rotation** | -180° to 180° | Pitch |
| **Y Rotation** | -180° to 180° | Yaw |
| **Z Rotation** | -180° to 180° | Roll |

---

## Scale Tool (R)

The Scale tool resizes entities.

### Gizmo Appearance

```
        ■ Y (green)
        │
        │
        └──────■ X (red)
       ╱
      ╱
     ■ Z (blue)
```

Box handles at the end of each axis.

### Axis Handles

| Handle | Color | Action |
|--------|-------|--------|
| **X Box** | Red | Scale along X axis |
| **Y Box** | Green | Scale along Y axis |
| **Z Box** | Blue | Scale along Z axis |

### Center Handle

| Handle | Action |
|--------|--------|
| **Center** | Uniform scale (all axes) |

### Usage

1. Select an entity
2. Press **R** for scale mode
3. Click and drag a scale handle
4. Release to confirm scale

### Tips

- Use center handle for uniform scaling
- Axis handles for non-uniform scaling
- Scale of (1, 1, 1) is the original size
- Scale of (2, 2, 2) is double size

### Scale Values

| Value | Effect |
|-------|--------|
| **1.0** | Original size |
| **2.0** | Double size |
| **0.5** | Half size |
| **-1.0** | Mirrored |
| **0.0** | Collapsed (avoid!) |

---

## Gizmo Interaction

### Click and Drag

1. Position cursor over a gizmo handle
2. Handle highlights when hovered
3. Click and hold
4. Drag to transform
5. Release to confirm

### Canceling

- Press **Escape** to cancel current drag (future)
- Use **Ctrl+Z** to undo after release

### Precision

- Larger viewport = more precise control
- Zoom in for fine adjustments
- Use Inspector for exact values

---

## Undo/Redo

All transform operations are undoable:

| Shortcut | Action |
|----------|--------|
| **Ctrl+Z** / **Cmd+Z** | Undo last transform |
| **Ctrl+Y** / **Cmd+Shift+Z** | Redo |

### Undo Merging

Continuous dragging creates a single undo entry:
- Start dragging → single operation begins
- Continue dragging → values update
- Release → operation ends, added to undo stack

This means one undo reverts the entire drag, not each intermediate position.

---

## Inspector Transforms

You can also edit transforms numerically in the Inspector panel.

### Position

| Field | Type | Example |
|-------|------|---------|
| **X** | Float | 5.0 |
| **Y** | Float | 2.5 |
| **Z** | Float | -3.0 |

### Rotation

| Field | Type | Range | Example |
|-------|------|-------|---------|
| **X** | Float | -180 to 180 | 45.0 |
| **Y** | Float | -180 to 180 | 90.0 |
| **Z** | Float | -180 to 180 | 0.0 |

Values are in degrees.

### Scale

| Field | Type | Example |
|-------|------|---------|
| **X** | Float | 1.0 |
| **Y** | Float | 2.0 |
| **Z** | Float | 1.0 |

---

## Camera Navigation

While using transform tools, you can still navigate using Alt+mouse:

| Control | Action | Cursor |
|---------|--------|--------|
| **Alt + Left-drag** | Orbit camera | Grab |
| **Alt + Middle-drag** | Pan camera | Grabbing |
| **Alt + Right-drag** | Zoom | NS Resize |
| **Scroll** | Zoom | Default |
| **F** | Focus on selection | - |

> **Tip:** The Alt modifier prevents accidental camera movement while manipulating gizmos.

---

## Best Practices

### Precision Work

1. Press **F** to focus on entity
2. Zoom in for better precision
3. Use Inspector for exact values
4. Use single-axis handles for alignment

### Common Workflows

| Task | Approach |
|------|----------|
| **Position object on ground** | Translate Y to 0 via Inspector |
| **Rotate 90 degrees** | Enter 90 in Inspector |
| **Double size** | Scale to (2, 2, 2) via Inspector |
| **Align to axis** | Use single-axis gizmo handles |

### Avoiding Problems

| Problem | Solution |
|---------|----------|
| **Scale is 0** | Never scale to zero |
| **Object disappeared** | Check position, may have moved far |
| **Rotation looks wrong** | Gimbal lock - adjust in different order |

---

## Troubleshooting

### Gizmo Not Showing

1. Check if an entity is selected
2. Check tool mode (Q = no gizmo)
3. Entity might be too far from camera

### Gizmo Hard to Grab

1. Zoom in closer
2. Try a different axis
3. Use Inspector for precise values

### Transform Feels Inverted

1. Camera might be behind object
2. Orbit camera to a better angle

---

*Last Updated: January 2026*
