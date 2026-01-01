# Scene Management

This guide covers creating, saving, loading, and managing scenes in the Vibe Editor.

## What is a Scene?

A scene is a container for all entities in your game level or environment. Scenes include:

- **Entities**: All objects in the scene (players, enemies, lights, cameras)
- **Hierarchy**: Parent-child relationships between entities
- **Transforms**: Position, rotation, and scale of each entity
- **Components**: Meshes, materials, physics bodies, and other data

## Scene File Format

Vibe scenes are stored as JSON files with the `.scene.json` extension:

```json
{
  "id": "550e8400-e29b-41d4-a716-446655440000",
  "name": "My Level",
  "entities": [
    {
      "id": "a1b2c3d4-...",
      "name": "Player",
      "transform": {
        "position": [0, 1, 0],
        "rotation": [0, 0, 0, 1],
        "scale": [1, 1, 1]
      },
      "components": {
        "Mesh": { "source": "Cube" }
      }
    }
  ]
}
```

---

## Creating a New Scene

### Method 1: Toolbar Button

1. Click **New** in the toolbar
2. The current scene is cleared
3. A new empty scene is created

### Method 2: Keyboard

1. Press **N** to create a new scene

### What Happens

- All existing entities are removed
- The scene is reset to an empty state
- Unsaved changes are **not** automatically saved (you'll be prompted)

---

## Saving a Scene

### First Save

1. Click **Save** in the toolbar (or Ctrl+S / Cmd+S)
2. A file dialog appears
3. Navigate to your desired location
4. Enter a filename (e.g., `level1.scene.json`)
5. Click Save

### Subsequent Saves

After the first save, the scene file path is remembered:
- Click **Save** to overwrite the existing file
- No dialog appears for subsequent saves

### Save Location

Recommended structure:
```
your-project/
├── assets/
│   ├── models/
│   └── textures/
└── scenes/
    ├── level1.scene.json
    ├── level2.scene.json
    └── main-menu.scene.json
```

---

## Opening a Scene

### Method 1: Toolbar

1. Click **Open** in the toolbar
2. A file dialog appears
3. Navigate to your scene file
4. Select the `.scene.json` file
5. Click Open

### Method 2: Asset Browser

1. Navigate to the scene file in the Asset Browser
2. **Double-click** to open it

### What Happens

- The current scene is replaced
- All entities from the file are loaded
- The Hierarchy panel updates to show the new entities
- The camera resets to the default position

---

## Scene Dirty State

The editor tracks whether your scene has unsaved changes:

| Indicator | Meaning |
|-----------|---------|
| `Scene: MyLevel` | No unsaved changes |
| `Scene: MyLevel *` | Unsaved changes (dirty) |

### Actions that Mark Scene as Dirty

- Creating an entity
- Deleting an entity
- Moving, rotating, or scaling an entity
- Changing entity properties
- Renaming an entity

### Undo and Dirty State

- Using **Undo** may clear the dirty flag if you undo all changes
- Using **Redo** will mark the scene as dirty again

---

## Play Mode

Play mode lets you test your scene in real-time.

### Starting Play Mode

| Method | Action |
|--------|--------|
| **Toolbar** | Click **Play** button |
| **Keyboard** | Press **Space** |

### Play Mode Behavior

When play mode starts:
1. The current scene state is saved internally
2. Physics simulation begins
3. Scripts start executing
4. The camera may switch to a game camera

### Pausing

| Method | Action |
|--------|--------|
| **Toolbar** | Click **Pause** button |
| **Keyboard** | Press **P** |

When paused:
- Physics and scripts are frozen
- You can still orbit the camera
- Entities maintain their current state

### Stopping Play Mode

| Method | Action |
|--------|--------|
| **Toolbar** | Click **Stop** button |
| **Keyboard** | Press **Space** |

When stopped:
1. The scene is restored to its pre-play state
2. All runtime changes are discarded
3. The editor camera is restored

### Play Mode States

```
┌─────────────────────────────────────────────────────────────┐
│                                                             │
│    [Edit Mode]  ──Space──>  [Playing]  ──P──>  [Paused]   │
│         ^                       │                  │        │
│         │                       │                  │        │
│         └───────Space───────────┴────────Space─────┘        │
│                                                             │
└─────────────────────────────────────────────────────────────┘
```

### Visual Indicators

| State | Toolbar | Status Bar |
|-------|---------|------------|
| **Edit** | Play button normal | `[Edit Mode]` |
| **Playing** | Play button green | `[Playing]` green |
| **Paused** | Pause button yellow | `[Paused]` yellow |

---

## Scene Hierarchy

Entities can be organized in parent-child relationships:

```
Scene
├── Environment
│   ├── Ground
│   ├── Trees
│   └── Rocks
├── Player
│   └── Camera
└── Enemies
    ├── Enemy1
    └── Enemy2
```

### Benefits of Hierarchy

| Feature | Description |
|---------|-------------|
| **Organization** | Group related entities together |
| **Transform Inheritance** | Children inherit parent transforms |
| **Batch Operations** | Operate on entire groups |

### Transform Inheritance

When a parent entity transforms:
- Children move with the parent
- Children's local transforms are relative to the parent
- World transforms are automatically calculated

---

## Best Practices

### Naming Conventions

| Entity Type | Example Names |
|-------------|---------------|
| **Players** | `Player`, `Player_01` |
| **Enemies** | `Enemy_Goblin`, `Enemy_Boss` |
| **Environment** | `Ground`, `Wall_North`, `Tree_01` |
| **Lights** | `Light_Main`, `Light_Fill` |
| **Cameras** | `Camera_Main`, `Camera_Cutscene` |

### Scene Organization

1. **Group by function**: Environment, Characters, Lights
2. **Use empty parent entities** as folders
3. **Keep hierarchy shallow** when possible
4. **Name everything** descriptively

### Save Frequently

- Save after major changes
- Before testing in play mode
- After completing a section

---

## Troubleshooting

### Scene Won't Load

**Check file format:**
- Ensure the file ends with `.scene.json`
- Verify the JSON is valid
- Check for missing commas or brackets

**Check console:**
- Look for error messages in the Console panel
- Run with `RUST_LOG=debug` for more info

### Changes Not Saved

**Verify dirty state:**
- Check for `*` next to scene name
- Scene should show as dirty after changes

**Check file permissions:**
- Ensure you have write access to the file location

### Play Mode Issues

**Scene doesn't restore:**
- Stop play mode before closing
- Check console for errors during stop

---

*Last Updated: January 2026*
