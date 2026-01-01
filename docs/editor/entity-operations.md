# Entity Operations

This guide covers creating, selecting, modifying, and deleting entities in the Vibe Editor.

## What is an Entity?

An entity is a container for components in the Entity Component System (ECS). Every object in your scene is an entity:

- **Characters**: Players, enemies, NPCs
- **Environment**: Ground, walls, trees, props
- **Lights**: Directional, point, spot lights
- **Cameras**: Main camera, cutscene cameras
- **Effects**: Particles, audio sources

Each entity has:
- A unique identifier (UUID)
- A name (for display)
- A transform (position, rotation, scale)
- Zero or more components

---

## Creating Entities

### Method 1: Keyboard

Press **N** to create a new entity at the origin.

### Method 2: Menu (Future)

Right-click in Hierarchy → Create Entity

### Default New Entity

When you create an entity:

| Property | Default Value |
|----------|---------------|
| **Name** | "Entity" |
| **Position** | (0, 0, 0) |
| **Rotation** | Identity (no rotation) |
| **Scale** | (1, 1, 1) |
| **Components** | None |

---

## Selecting Entities

### Method 1: Hierarchy Panel

Click on an entity name in the Hierarchy panel.

### Method 2: Viewport

Click on an entity in the 3D viewport.

### Selection Indicators

| Location | Indicator |
|----------|-----------|
| **Hierarchy** | Highlighted background |
| **Viewport** | Gizmo appears at entity |
| **Inspector** | Shows entity properties |
| **Status Bar** | Shows "Selected: [name]" |

### Deselecting

- Click empty space in the viewport
- The selection is cleared
- Inspector shows "No Selection"

---

## Modifying Entities

### Renaming

1. Select the entity
2. In the Inspector panel, find the **Name** field
3. Click the field and type a new name
4. Press **Enter** to confirm

### Enabling/Disabling

1. Select the entity
2. In the Inspector, toggle the **Enabled** checkbox
3. Disabled entities may not render or participate in physics

### Transform Properties

Transform properties can be edited in the Inspector:

| Property | Fields | Description |
|----------|--------|-------------|
| **Position** | X, Y, Z | World position |
| **Rotation** | X, Y, Z | Euler angles (degrees) |
| **Scale** | X, Y, Z | Scale factors |

### Editing Transform Values

1. Click on a value field
2. Type the new value
3. Press **Tab** to move to next field, or **Enter** to confirm

### Transform via Gizmo

Use the viewport gizmos for visual transform editing:

| Tool | Key | Action |
|------|-----|--------|
| **Translate** | W | Drag arrows to move |
| **Rotate** | E | Drag rings to rotate |
| **Scale** | R | Drag handles to scale |

See [Transform Tools](transform-tools.md) for detailed gizmo usage.

---

## Deleting Entities

### Method 1: Keyboard

1. Select the entity
2. Press **Delete** key

### Method 2: Menu (Future)

Right-click → Delete

### Delete Behavior

When you delete an entity:
- The entity is removed from the scene
- The operation is **undoable** (Ctrl+Z)
- Child entities are **also deleted**
- Selection is cleared

### Undo Delete

Press **Ctrl+Z** (or **Cmd+Z** on macOS) immediately after deleting to restore the entity.

---

## Entity Hierarchy

### Parent-Child Relationships

Entities can be organized in a hierarchy:

```
Player (parent)
└── Camera (child)
└── Weapon (child)
```

### Benefits

| Feature | Description |
|---------|-------------|
| **Organization** | Group related objects |
| **Transform Inheritance** | Children follow parent |
| **Logical Structure** | Reflects game logic |

### Reparenting (Future)

Drag and drop in Hierarchy to change parent.

---

## Entity Components

Entities can have components attached that add functionality.

### Common Components

| Component | Description |
|-----------|-------------|
| **Mesh** | 3D geometry to render |
| **Material** | Surface appearance |
| **RigidBody** | Physics simulation |
| **Collider** | Collision shape |
| **Light** | Illuminate the scene |
| **Camera** | View the scene |

### Viewing Components

1. Select an entity
2. Look at the Inspector panel
3. Components appear as collapsible sections below Transform

### Component Properties

Each component has its own properties:

```
Mesh
├── Source: Cube
└── (other mesh properties)

Material  
├── Color: [0.8, 0.2, 0.2, 1.0]
├── Metallic: 0.5
└── Roughness: 0.3
```

### Adding Components (Future)

Click **Add Component** button in Inspector.

### Removing Components (Future)

Right-click component header → Remove.

---

## Undo/Redo

All entity operations support undo/redo:

| Operation | Undoable |
|-----------|----------|
| Create entity | Yes |
| Delete entity | Yes |
| Rename entity | Yes |
| Transform change | Yes |
| Property change | Yes |

### Undo Shortcuts

| Platform | Undo | Redo |
|----------|------|------|
| **Windows/Linux** | Ctrl+Z | Ctrl+Y |
| **macOS** | Cmd+Z | Cmd+Shift+Z |

### Undo Stack

- Multiple operations can be undone in sequence
- Redo is available after undo
- Making a new change clears the redo stack

---

## Multi-Selection (Future)

The editor will support selecting multiple entities:

| Modifier | Action |
|----------|--------|
| **Ctrl+Click** | Add to selection |
| **Shift+Click** | Range selection |
| **Ctrl+A** | Select all |

---

## Copy/Paste (Future)

| Shortcut | Action |
|----------|--------|
| **Ctrl+C** | Copy selected entities |
| **Ctrl+V** | Paste entities |
| **Ctrl+D** | Duplicate selection |

---

## Best Practices

### Naming

- Use descriptive names: `Enemy_Goblin_01` not `Entity_42`
- Use prefixes for types: `Light_`, `Camera_`, `Trigger_`
- Keep names unique within context

### Organization

- Group related entities under parent "folders"
- Use empty entities as organizational containers
- Keep hierarchy depth reasonable (3-4 levels max)

### Transform

- Use round numbers when possible (0, 1, 2, not 0.9999)
- Reset scale to (1, 1, 1) when done scaling
- Use **F** to focus before precision editing

---

## Troubleshooting

### Entity Not Visible

1. Check if entity is at camera location
2. Check if scale is not zero
3. Check if entity has a mesh component
4. Check if entity is enabled

### Can't Select Entity

1. Entity might be behind another
2. Try clicking in Hierarchy instead
3. Check if entity exists in scene

### Transform Not Updating

1. Make sure entity is selected
2. Try pressing Enter after typing
3. Check console for errors

---

*Last Updated: January 2026*
