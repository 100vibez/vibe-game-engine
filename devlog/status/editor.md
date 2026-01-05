# Visual Editor - Current Status

Native desktop visual scene editor built on vibe-ui.

**Status:** In Progress - Core complete, undo/redo complete, asset browser complete

---

## What's Working

See [editor-foundation.md](../archive/editor-foundation.md) for completed features.

### Recently Completed

| Feature | Completed | Notes |
|---------|-----------|-------|
| Undo/Redo integration | Jan 2026 | CommandHistory wired into EditorApp |
| Ctrl+Z/Cmd+Z shortcuts | Jan 2026 | Platform-aware keyboard shortcuts |
| Ctrl+Y/Cmd+Shift+Z redo | Jan 2026 | Redo shortcuts |
| Gizmo transform commands | Jan 2026 | Drag operations create undo entries |
| Entity delete command | Jan 2026 | Delete key creates undo entry |
| Entity rename command | Jan 2026 | Rename via inspector creates undo entry |
| Asset browser panel | Jan 2026 | Added to left panel below Hierarchy |
| Asset browser events | Jan 2026 | Selection, open, drag events handled |
| Thumbnail cache polling | Jan 2026 | Background thumbnail loading wired |
| Drag-drop to viewport | Jan 2026 | Scene files load, GLTF/GLB create placeholder entities |
| Panel content clipping | Jan 2026 | Text and UI elements clip to panel bounds |
| Asset browser scrolling | Jan 2026 | Vertical and horizontal scrolling with scrollbars |
| Drag overlay feedback | Jan 2026 | Visual feedback during asset drag operations |
| Double-click to open scenes | Jan 2026 | Scene files load on double-click in Asset Browser |
| Context menus | Jan 2026 | Right-click menus for viewport and hierarchy |
| File dialogs | Jan 2026 | Open/Save/Save As with native dialogs (rfd) |
| Multi-selection | Jan 2026 | Ctrl+click to toggle, Shift+click for range |
| Copy/paste entities | Jan 2026 | Cmd+C/V with multi-selection support, undo/redo |
| Preferences persistence | Jan 2026 | Window size, position saved between sessions |
| Recent files tracking | Jan 2026 | Files tracked on open/save, persisted to disk |

---

## What's Not Done

### High Priority

| Feature | Status | Notes |
|---------|--------|-------|
| (none currently) | - | - |

### Medium Priority

| Feature | Status | Notes |
|---------|--------|-------|
| Asset thumbnails 3D | Not started | Mesh preview generation (requires GPU render) |

### Low Priority

| Feature | Status | Notes |
|---------|--------|-------|
| Preferences persistence | **Completed** | Save/load editor preferences (Jan 2026) |
| Recent files list | **Completed** | Quick access to recent scenes (Jan 2026) |
| Application menu bar | **Completed** | File, Edit, Window, Help menus (Jan 2026) |
| Dirty state indicator | **Completed** | Shows * in window title when unsaved (Jan 2026) |
| Autosave | **Completed** | Auto-saves dirty scenes with file path (Jan 2026) |
| Undo/Redo menu state | **Completed** | Edit menu items enabled/disabled based on history |

---

## Command System

The command pattern for undo/redo is implemented and integrated into EditorApp:

```rust
// Available commands (crates/vibe-editor/src/commands/)
- CreateEntityCommand     // Create new entity ✓
- DeleteEntityCommand     // Delete entity (stores data for undo) ✓
- RenameEntityCommand     // Rename entity ✓
- TransformChangeCommand  // Transform modification ✓
- AddComponentCommand     // Add component to entity (not wired)
- RemoveComponentCommand  // Remove component from entity (not wired)
- ReparentEntityCommand   // Change entity parent (not wired)
- PasteEntitiesCommand    // Paste copied entities (not wired)
- AddAssetToSceneCommand  // Add asset from browser ✓

// Command history - integrated into EditorApp
- EditorApp::execute_command(cmd)  // Execute and push to undo stack
- EditorApp::undo()                // Undo last command
- EditorApp::redo()                // Redo last undone command
- EditorApp::can_undo()            // Check if undo is available
- EditorApp::can_redo()            // Check if redo is available
```

**Status:** Core undo/redo wired. Component and hierarchy commands pending.

---

## Next Steps

### Phase A: Undo/Redo Integration - COMPLETE ✓

**Status:** Completed January 2026

**What was implemented:**
- Added `CommandHistory` and `keyboard_modifiers` fields to `EditorApp`
- Platform-aware shortcuts: Ctrl+Z/Y (Windows/Linux), Cmd+Z/Shift+Cmd+Z (macOS)
- Gizmo drag operations create `TransformChangeCommand` entries
- Delete key creates `DeleteEntityCommand` entries
- Entity rename creates `RenameEntityCommand` entries
- Removed legacy `UndoAction` enum from `EditorState`

**Files modified:**
- `app/mod.rs` - CommandHistory integration, keyboard shortcuts
- `state.rs` - Removed legacy undo_stack/redo_stack
- `app/panel_sync.rs` - Entity rename via command

**Remaining work (lower priority):**
- Connect component add/remove to commands
- Display undo/redo availability in toolbar

### Phase B: Asset Browser Completion - COMPLETE ✓

**Goal:** Browse and use project assets.

**Completed:**
- [x] Asset browser panel added to UI (below Hierarchy)
- [x] File system scanning (already in browser.rs)
- [x] Folder tree UI with expand/collapse
- [x] Asset type filtering (meshes, textures, scenes)
- [x] Search functionality
- [x] Event handling wired (selection, open, drag)
- [x] Thumbnail cache polling in render loop
- [x] Thumbnail display in asset browser (Jan 2026)
- [x] Drag-drop to viewport (Jan 2026) - creates entity at ground plane intersection

**Remaining (lower priority):**
- [x] Double-click to open scenes (Jan 2026)
- [ ] 3D mesh thumbnails (requires GPU render-to-texture)

**Files modified:**
- `app/ui_builder.rs` - Added asset browser panel
- `app/panel_sync.rs` - Added event handling, thumbnail transfer, viewport drop handling
- `app/renderer.rs` - Added event handler calls
- `thumbnails.rs` - poll() now returns newly ready thumbnails
- `panels/asset_browser/browser.rs` - Added get_image_paths_needing_thumbnails()
- `commands/asset.rs` - AddAssetToSceneCommand with undo/redo support

---

## Key File Locations

```
crates/vibe-editor/
├── src/
│   ├── main.rs              # Entry point
│   ├── app/
│   │   ├── mod.rs           # EditorApp main struct (~981 LOC)
│   │   ├── window_events.rs # ApplicationHandler impl
│   │   ├── event_handler.rs # Key code conversion
│   │   ├── renderer.rs      # Render loop
│   │   ├── render_state.rs  # GPU state
│   │   ├── ui_builder.rs    # UI construction
│   │   ├── panel_sync.rs    # UI<->State sync
│   │   ├── context_menus.rs # Context menu handling
│   │   ├── input.rs         # Camera/cursor input
│   │   ├── menus.rs         # Menu bar events
│   │   ├── playmode.rs      # Play mode transitions
│   │   ├── prefs.rs         # Preferences persistence
│   │   ├── scene_ops.rs     # Scene file operations
│   │   └── tools.rs         # Gizmo tool modes
│   ├── state.rs             # EditorState
│   ├── viewport.rs          # OrbitCamera
│   ├── grid.rs              # Grid rendering
│   ├── gizmo.rs             # Transform gizmos
│   ├── picking.rs           # Entity picking
│   ├── entity_renderer.rs   # Scene rendering
│   ├── context_menu.rs      # Context menu state
│   ├── preferences.rs       # Editor preferences
│   ├── thumbnails.rs        # Asset thumbnails
│   ├── commands/            # Undo/redo commands
│   └── panels/
│       ├── mod.rs           # Panel definitions
│       ├── inspector.rs     # Inspector panel
│       ├── console.rs       # Console panel
│       └── asset_browser/   # Asset browser (7 modules)
```

### Phase C: Context Menus - COMPLETE ✓

**Goal:** Right-click menus for viewport and hierarchy.

**Completed:**
- [x] Context menu state management (ContextMenuState, ContextMenuKind)
- [x] Right-click detection (stationary click vs camera orbit)
- [x] Menu widget integration with absolute positioning
- [x] Viewport context menu (Create submenu, entity actions)
- [x] Hierarchy context menu (Create, Delete, Copy, Paste)
- [x] Event handling for menu actions

**Files modified:**
- `app/mod.rs` - Context menu state, open/close logic, event handling
- `app/panel_sync.rs` - Menu event polling
- `app/renderer.rs` - Event handler calls
- `context_menu.rs` - Menu items and action processing

### Phase D: Application Menu Bar - COMPLETE ✓

**Goal:** Replace toolbar file buttons with a proper application menu bar.

**Menu Structure (Implemented):**
```
File                    Edit                    Window                  Help
├── New Scene (Ctrl+N)  ├── Undo (Ctrl+Z)       ├── Console (`)         ├── Documentation
├── Open... (Ctrl+O)    ├── Redo (Ctrl+Y)       ├── Inspector           ├── GitHub
├── Open Recent ►       ├── ─────────           ├── Hierarchy           ├── ─────────
├── ─────────           ├── Copy (Ctrl+C)       ├── Asset Browser       └── About
├── Save (Ctrl+S)       ├── Paste (Ctrl+V)      ├── ─────────
├── Save As...          ├── Duplicate (Ctrl+D)  └── Reset Layout
├── ─────────           ├── Delete (Del)
└── Exit                └── Select All (Ctrl+A)
```

**Completed:**
- [x] Add MenuBar widget to UI (above toolbar)
- [x] Create File, Edit, Window, Help menus
- [x] Wire menu events to existing handlers
- [x] Remove file buttons from toolbar
- [x] Migrate Recent Files to File > Open Recent submenu
- [x] Platform-aware shortcuts (Cmd vs Ctrl)
- [x] Open URLs in browser (Help > Documentation, GitHub)

---

*Last Updated: January 2026 - Phase A, B, C, D complete*
