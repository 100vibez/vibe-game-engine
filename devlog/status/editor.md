# Visual Editor - Current Status

Native desktop visual scene editor built on vibe-ui.

**Status:** Functional - Multi-scene editing, undo/redo, project system complete

---

## Architecture Overview

```
EditorApp
├── scene_manager: SceneManager        # Multi-scene management
│   └── Vec<OpenScene>
│       ├── document: SceneDocument    # Scene data
│       ├── selection: Vec<Uuid>       # Per-scene selection
│       ├── dirty: bool                # Per-scene dirty flag
│       ├── path: Option<PathBuf>      # Per-scene file path
│       └── command_history            # Per-scene undo/redo
├── current_project: Option<ProjectState>
├── play_state: PlayState              # Edit/Play/Pause modes
└── preferences: EditorPreferences     # Persisted settings
```

---

## What's Working

### Core Features

| Feature | Status | Notes |
|---------|--------|-------|
| Multi-scene editing | Complete | Tab bar, per-scene state |
| Undo/Redo | Complete | Per-scene command history |
| Project system | Complete | Create, open, save projects |
| Asset browser | Complete | Thumbnails, drag-drop, search |
| Scene hierarchy | Complete | Tree view with selection |
| Inspector panel | Complete | Property grid for entities |
| Transform gizmos | Complete | Translate/rotate/scale |
| Context menus | Complete | Viewport and hierarchy |
| Menu bar | Complete | File/Edit/Window/Help |
| Preferences | Complete | Window size, recent files |
| Play mode | Complete | Play/pause/stop with restore |
| Docking layout | Complete | Resizable panels, presets |

### Keyboard Shortcuts

| Key | Action |
|-----|--------|
| W/E/R/Q | Gizmo modes (translate/rotate/scale/none) |
| T | New scene |
| F | Focus selected entity |
| Delete | Delete selected (undoable) |
| Ctrl+Z | Undo |
| Ctrl+Y | Redo |
| Ctrl+S | Save scene |
| Ctrl+C/V | Copy/paste entities |
| Ctrl+Tab | Next scene tab |
| Space | Toggle play mode |

---

## Command System

Per-scene undo/redo via `OpenScene::command_history`:

```rust
// Available commands (crates/vibe-editor/src/commands/)
CreateEntityCommand      // Create new entity
DeleteEntityCommand      // Delete entity (stores data for undo)
RenameEntityCommand      // Rename entity
TransformChangeCommand   // Transform modification
PasteEntitiesCommand     // Paste copied entities
AddAssetToSceneCommand   // Add asset from browser

// Usage through EditorApp
editor.execute_command(cmd)  // Execute and push to undo stack
editor.undo()                // Undo last command (active scene)
editor.redo()                // Redo last undone command
```

---

## Key File Locations

```
crates/vibe-editor/src/
├── main.rs                 # Entry point
├── app/
│   ├── mod.rs              # EditorApp main struct
│   ├── window_events.rs    # ApplicationHandler impl
│   ├── renderer.rs         # Render loop
│   ├── ui_builder.rs       # UI construction
│   ├── panel_sync/         # UI<->State sync (hierarchy, inspector, etc.)
│   ├── context_menus.rs    # Context menu handling
│   ├── menus.rs            # Menu bar events
│   ├── playmode.rs         # Play mode + PlayState enum
│   ├── scene_ops.rs        # Scene file operations
│   ├── project_ops.rs      # Project operations
│   └── project_state.rs    # Project state management
├── scene/
│   ├── manager.rs          # SceneManager (multi-scene)
│   └── open_scene.rs       # OpenScene (per-scene state)
├── layout/                 # Docking system
│   ├── layout_manager.rs   # Layout persistence
│   ├── panel_registry.rs   # Panel definitions
│   └── default_layouts.rs  # Standard/Wide/Debug presets
├── commands/               # Undo/redo commands
├── panels/
│   ├── inspector.rs        # Inspector panel
│   ├── console.rs          # Console panel
│   └── asset_browser/      # Asset browser (7 modules)
├── gizmo/                  # Transform gizmos (4 modules)
├── viewport.rs             # OrbitCamera
├── grid.rs                 # Grid rendering
├── picking.rs              # Entity picking
├── preferences.rs          # Editor preferences
├── recent_projects.rs      # Recent projects tracking
└── thumbnails.rs           # Asset thumbnails
```

---

## What's Not Done

### Medium Priority

| Feature | Status | Notes |
|---------|--------|-------|
| 3D asset thumbnails | Not started | GPU render-to-texture for mesh preview |
| Confirm save dialog | Not started | Prompt before losing unsaved changes |
| Tab drag reordering | Not started | Reorder scene tabs by dragging |

### Low Priority

| Feature | Status | Notes |
|---------|--------|-------|
| Per-scene camera | Not started | Remember camera position per scene |
| Scene preview in tabs | Not started | Thumbnail on hover |

---

*Last Updated: January 2026 - EditorState removed, SceneManager is sole source of truth*
