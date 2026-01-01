# Visual Editor - Current Status

Native desktop visual scene editor built on vibe-ui.

**Status:** In Progress - Core complete, undo/redo complete, asset browser pending

---

## What's Working

See [completed/editor-foundation.md](../completed/editor-foundation.md) for completed features.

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

---

## What's Not Done

### High Priority

| Feature | Status | Notes |
|---------|--------|-------|
| Asset browser thumbnails | In progress | Cache exists, needs display wiring |
| Drag-drop to viewport | Not started | Drop zone detection needed |

### Medium Priority

| Feature | Status | Notes |
|---------|--------|-------|
| Asset thumbnails | Not started | Mesh/texture preview generation |
| Drag-drop to scene | Not started | Drop assets into viewport |
| Context menus | Stub exists | Right-click menus for entities |
| File dialogs | Not started | Open/Save dialogs (rfd crate ready) |
| Multi-selection | Not started | Select multiple entities |
| Copy/paste entities | Not started | Clipboard operations |

### Low Priority

| Feature | Status | Notes |
|---------|--------|-------|
| Preferences persistence | Stub exists | Save/load editor preferences |
| Recent files list | Not started | Quick access to recent scenes |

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
- AddAssetToSceneCommand  // Add asset from browser (not wired)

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

### Phase B: Asset Browser Completion - IN PROGRESS

**Goal:** Browse and use project assets.

**Completed:**
- [x] Asset browser panel added to UI (below Hierarchy)
- [x] File system scanning (already in browser.rs)
- [x] Folder tree UI with expand/collapse
- [x] Asset type filtering (meshes, textures, scenes)
- [x] Search functionality
- [x] Event handling wired (selection, open, drag)
- [x] Thumbnail cache polling in render loop

**Remaining:**
- [ ] Double-click to open scenes (needs scene loading API)
- [ ] Drag-drop to viewport (needs drop zone detection)
- [ ] Thumbnail display in asset browser (needs wiring)

**Files modified:**
- `app/ui_builder.rs` - Added asset browser panel
- `app/panel_sync.rs` - Added event handling
- `app/renderer.rs` - Added event handler calls

---

## Key File Locations

```
crates/vibe-editor/
├── src/
│   ├── main.rs              # Entry point
│   ├── app/
│   │   ├── mod.rs           # EditorApp main struct
│   │   ├── event_handler.rs # Input handling
│   │   ├── renderer.rs      # Render loop
│   │   ├── render_state.rs  # GPU state
│   │   ├── ui_builder.rs    # UI construction
│   │   └── panel_sync.rs    # UI<->State sync
│   ├── state.rs             # EditorState
│   ├── viewport.rs          # OrbitCamera
│   ├── grid.rs              # Grid rendering
│   ├── gizmo.rs             # Transform gizmos
│   ├── picking.rs           # Entity picking
│   ├── entity_renderer.rs   # Scene rendering
│   ├── context_menu.rs      # Context menus (stub)
│   ├── preferences.rs       # Editor preferences (stub)
│   ├── thumbnails.rs        # Asset thumbnails (stub)
│   ├── commands/            # Undo/redo commands
│   └── panels/
│       ├── mod.rs           # Panel definitions
│       ├── inspector.rs     # Inspector panel
│       ├── console.rs       # Console panel (stub)
│       └── asset_browser/   # Asset browser
```

---

*Last Updated: January 2026 - Phase A complete, Phase B in progress*
