# Getting Started with the Editor

This guide will help you launch the Vibe Editor and create your first scene.

## Prerequisites

Before running the editor, ensure you have:

- **Rust 1.77+** installed via [rustup](https://rustup.rs)
- **Git** for cloning the repository
- A GPU supporting WebGPU (DirectX 12, Metal, or Vulkan)

## Running the Editor

### From the Command Line

Navigate to the vibe-game-engine directory and run:

```bash
# Standard launch
cargo run -p vibe-editor

# With debug logging enabled
RUST_LOG=debug cargo run -p vibe-editor

# Release build (faster, but longer compile time)
cargo run -p vibe-editor --release
```

### Build Options

| Command | Description |
|---------|-------------|
| `cargo run -p vibe-editor` | Debug build, fastest compile |
| `cargo run -p vibe-editor --release` | Release build, fastest runtime |
| `RUST_LOG=info cargo run -p vibe-editor` | Show info-level logs |
| `RUST_LOG=debug cargo run -p vibe-editor` | Show debug-level logs |

## First Launch

When you first launch the editor, you'll see:

1. **Empty Scene**: A new untitled scene with no entities
2. **3D Grid**: A reference grid on the XZ plane
3. **Orbit Camera**: Default camera positioned to view the origin

## Creating Your First Scene

### Step 1: Create an Entity

Press **N** to create a new entity, or use the toolbar:

```
Toolbar: [New] button → Creates empty entity
```

A new entity named "Entity" will appear in the Hierarchy panel.

### Step 2: Select the Entity

- **Click** on the entity in the Hierarchy panel, or
- **Click** on the entity in the 3D viewport

The entity will be highlighted and the Inspector panel will show its properties.

### Step 3: Transform the Entity

With the entity selected:

1. Press **W** for translate mode
2. Click and drag the gizmo arrows to move the entity
3. Press **E** for rotate mode
4. Press **R** for scale mode

### Step 4: Save the Scene

Press **Ctrl+S** (or **Cmd+S** on macOS) to save:

1. A file dialog will appear
2. Choose a location and name (e.g., `my-scene.scene.json`)
3. Click Save

## Editor Layout

The default layout consists of resizable panels. You can drag the splitter bars between panels to customize the layout to your preference.

```
┌──────────────────────────────────────────────────────────────┐
│                         Toolbar                               │
├──────────┬────────────────────────────────────┬──────────────┤
│          │                                    │              │
│Hierarchy ◄──────────  Viewport  ─────────────►  Inspector   │
│          │                                    │              │
├────▲─────┤                                    │              │
│    │     ├──────────────▲─────────────────────┤              │
│ Assets   │              │                     │              │
│    │     │           Console                  │              │
│    ▼     │              ▼                     │              │
├──────────┴────────────────────────────────────┴──────────────┤
│                        Status Bar                             │
└──────────────────────────────────────────────────────────────┘

◄──► Drag horizontally to resize    ▲│▼ Drag vertically to resize
```

| Panel | Purpose |
|-------|---------|
| **Toolbar** | File operations, tool selection, play controls |
| **Hierarchy** | Entity tree view with parent-child relationships |
| **Assets** | Project file browser |
| **Viewport** | 3D scene view with camera and gizmos |
| **Console** | Log messages, warnings, and errors |
| **Inspector** | Property editor for selected entity |
| **Status Bar** | Selection info, entity count, camera position, FPS |

**Tip:** The cursor changes to a resize arrow when hovering over panel splitters.

## Navigation

### Viewport Camera Controls

| Action | Control |
|--------|---------|
| **Orbit** | Right-click + drag |
| **Pan** | Middle-click + drag |
| **Zoom** | Scroll wheel |
| **Focus** | Press **F** with entity selected |

### Quick Navigation

| Shortcut | Action |
|----------|--------|
| **F** | Focus camera on selected entity |
| **T** | Load test scene (development) |
| **N** | Create new entity |

## Essential Shortcuts

| Shortcut | Action |
|----------|--------|
| **W** | Translate tool |
| **E** | Rotate tool |
| **R** | Scale tool |
| **Q** | Select tool (no gizmo) |
| **Delete** | Delete selected entity |
| **Ctrl+Z** | Undo |
| **Ctrl+Y** | Redo |
| **Space** | Toggle play mode |

## Next Steps

Now that you have the editor running:

- Learn about the [User Interface](user-interface.md) in detail
- Master [Keyboard Shortcuts](keyboard-shortcuts.md)
- Understand [Scene Management](scene-management.md)
- Explore [Entity Operations](entity-operations.md)

## Troubleshooting

### Editor Won't Start

**Check GPU support:**
```bash
# Linux - check Vulkan
vulkaninfo | head -20

# The editor requires WebGPU-compatible GPU
```

**Check for errors:**
```bash
RUST_LOG=error cargo run -p vibe-editor 2>&1
```

### Black Viewport

This usually indicates a GPU or driver issue:
- Update your graphics drivers
- Ensure your GPU supports Vulkan 1.1+ (Linux), Metal (macOS), or DirectX 12 (Windows)

### Slow Performance

Try a release build:
```bash
cargo run -p vibe-editor --release
```

### Build Errors

Clean and rebuild:
```bash
cargo clean
cargo build -p vibe-editor
```

---

*Last Updated: January 2026*
