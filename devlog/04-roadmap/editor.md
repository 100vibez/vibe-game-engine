# Editor Roadmap

Future development phases for the visual editor.

---

## Completed Phases

### Phase A: Undo/Redo Integration ✅
Completed January 2026. See [current/editor.md](../current/editor.md).

### Phase B: Asset Browser ✅
Completed January 2026. Full asset browser with thumbnails, drag-drop, search.

### Phase C: Context Menus & Popups ✅
Completed January 2026. Right-click context menus throughout editor.

### Phase D: Application Menu Bar ✅
Completed January 2026. File/Edit/Window/Help menus with shortcuts.

### Phase E: Editor Polish ✅
Completed January 2026:
- File dialogs (Open/Save/Save As) via rfd crate
- Dirty state indicator in window title
- Recent files list in File menu
- Autosave functionality
- Multi-selection support (Shift+click, Ctrl+click)
- Copy/paste entities (Ctrl+C, Ctrl+V)
- Duplicate entity (Ctrl+D)
- Preferences persistence
- Unity/Unreal-style camera controls (Alt+LMB orbit, Alt+MMB pan, Alt+RMB zoom)
- Cursor feedback during camera navigation and gizmo operations
- Submenu support in menu bar (Edit → Create)
- Context menu submenu support (Create > Cube/Plane/Sphere)
- Improved no-scene UX (clear message, disabled context menu)

---

## In Progress

### Phase F: Advanced Layout (Docking System)

**Goal:** Flexible, resizable, dockable panel system.

**Detailed Plan:** See [current/phase-f-docking.md](../current/phase-f-docking.md)

#### Phase F.1: SplitPanel Widget ✅

| Task | Priority | Status |
|------|----------|--------|
| Create SplitPanel widget | High | ✅ Complete |
| Horizontal/vertical split modes | High | ✅ Complete |
| Draggable splitter with hover feedback | High | ✅ Complete |
| Min/max ratio constraints | Medium | ✅ Complete |
| Cursor icons (resize cursors on hover) | Medium | ✅ Complete |
| `child_bounds()` for child layout | High | ✅ Complete |
| HoverEnter/HoverLeave event handling | Medium | ✅ Complete |
| Unit tests | Medium | ✅ Complete (24 tests) |

#### Phase F.2: TabControl Widget ✅

| Task | Priority | Status |
|------|----------|--------|
| Tab bar with clickable tabs | High | ✅ Complete |
| Tab close buttons (× on closable tabs) | Medium | ✅ Complete |
| Overflow scrolling with arrow buttons | Medium | ✅ Complete |
| Mouse wheel horizontal scrolling | Low | ✅ Complete |
| TabChangedEvent and TabClosedEvent | Medium | ✅ Complete |
| `child_bounds()` for content layout | High | ✅ Complete |
| Tab drag initiation (for docking) | Medium | Future |
| Tab reordering | Medium | Future |

#### Phase F.3: DockContainer Widget

| Task | Priority | Status |
|------|----------|--------|
| Binary split tree data model | High | Not started |
| Build widget tree from layout | High | Not started |
| Serialize/deserialize layout | High | Not started |
| Drop zone hit detection | Medium | Not started |
| Drop zone preview overlay | Medium | Not started |
| Panel insert/remove operations | Medium | Not started |

#### Phase F.4: Editor Integration

| Task | Priority | Status |
|------|----------|--------|
| Panel registry (definitions + factories) | High | Not started |
| Default layouts (Standard, Wide, Debug) | High | Not started |
| Replace hardcoded ui_builder layout | High | Not started |
| Window menu: show/hide panels | Medium | Not started |
| Window menu: Reset Layout | Medium | Not started |

#### Phase F.5: Layout Persistence

| Task | Priority | Status |
|------|----------|--------|
| Save layout to preferences | Medium | Not started |
| Load layout on startup | Medium | Not started |
| Named layout presets | Low | Not started |
| Manage layouts dialog | Low | Not started |

#### Phase F.6: Drag-and-Drop Docking

| Task | Priority | Status |
|------|----------|--------|
| Drag panel from tab header | Low | Not started |
| Drop to split existing panel | Low | Not started |
| Drop to create tab group | Low | Not started |
| Visual feedback during drag | Low | Not started |

**Files created/updated:**
- `vibe-ui/src/widgets/split_panel.rs` ✅ Complete
- `vibe-ui/src/widgets/tab_control.rs` ✅ Complete
- `vibe-ui/src/widgets/mod.rs` ✅ Updated
- `vibe-ui/src/lib.rs` ✅ Updated (prelude exports)
- `vibe-ui/src/widget.rs` ✅ Updated (`child_bounds()`, `cursor_icon()`)
- `vibe-ui/src/event.rs` ✅ Updated (`HoverEnter`, `HoverLeave`, `CursorIcon`)
- `vibe-ui/src/context.rs` ✅ Updated (hover events, cursor support)
- `vibe-editor/src/app/ui_builder.rs` ✅ Updated (uses SplitPanel)
- `vibe-editor/src/app/mod.rs` ✅ Updated (cursor handling)

**Files to create (for DockContainer):**
- `vibe-ui/src/widgets/dock_container.rs`
- `vibe-editor/src/layout/mod.rs`
- `vibe-editor/src/layout/panel_registry.rs`
- `vibe-editor/src/layout/default_layouts.rs`
- `vibe-editor/src/layout/layout_manager.rs`

**Files to modify (for DockContainer):**
- `vibe-editor/src/preferences.rs` (layout persistence)

---

## Future Phases

### Phase G: Play Mode Enhancement

**Goal:** Test gameplay in editor.

| Task | Priority |
|------|----------|
| Spawn scene into ECS World on Play | High |
| Run game systems (physics, scripts) | High |
| Game camera vs editor camera switching | High |
| Frame stepping (advance one frame) | Medium |
| Debug visualization (colliders, velocities) | Medium |
| Console panel for logs during play | Low |

### Phase H: 3D Asset Thumbnails

**Goal:** Preview 3D assets in asset browser.

| Task | Priority |
|------|----------|
| GPU render-to-texture for mesh preview | Medium |
| Orbit camera for thumbnail generation | Medium |
| Cache generated thumbnails to disk | Low |

### Phase I: Advanced Features (Future)

| Feature | Description |
|---------|-------------|
| Prefab system | Reusable entity templates |
| Material editor | Visual shader/material editing |
| Animation editor | Timeline-based animation |
| Terrain editor | Heightmap-based terrain |
| Particle editor | Visual particle system editing |
| Script editor | Code editing with hot reload |

---

## Architecture: Docking System

### Data Model

```
DockLayout
├── root: DockNode (tree structure)
│   ├── Split { direction, ratio, first, second }
│   ├── Stack { active_index, panels[] }
│   ├── Leaf { panel_id }
│   └── Empty
└── floating: FloatingPanel[] (future)
```

### Default Layout

```
┌──────────────────────────────────────────────────────────────┐
│ Menu Bar                                                      │
├──────────────────────────────────────────────────────────────┤
│ Toolbar                                                       │
├────────────┬─────────────────────────────────┬───────────────┤
│ Hierarchy  │                                 │               │
│ (20%)      │         Viewport                │   Inspector   │
├────────────┤         (60%)                   │   (20%)       │
│ Assets     │                                 │               │
│            ├─────────────────────────────────┤               │
│            │         Console (30%)           │               │
└────────────┴─────────────────────────────────┴───────────────┘
```

### Panel Registry

| Panel ID | Title | Min Size | Closable |
|----------|-------|----------|----------|
| `hierarchy` | Scene Hierarchy | 150x100 | No |
| `assets` | Asset Browser | 150x100 | No |
| `viewport` | Viewport | 200x200 | No |
| `inspector` | Inspector | 200x100 | No |
| `console` | Console | 200x80 | Yes |

---

*Last Updated: January 2026*
