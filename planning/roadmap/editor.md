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
- Improved no-scene UX (clear message, disabled context menu)

---

## In Progress

### Phase F: Advanced Layout (DockPanel)

**Goal:** Dockable, rearrangeable editor panels.

| Task | Priority | Status |
|------|----------|--------|
| Implement DockPanel widget in vibe-ui | High | Not started |
| Implement SplitPanel for resizable dividers | High | Not started |
| Allow panel drag/drop to dock zones | Medium | Not started |
| Tab multiple panels together | Medium | Not started |
| Save/restore panel layout in preferences | Low | Not started |
| Default layouts (standard, wide viewport, debug) | Low | Not started |

**Files to create:**
- `vibe-ui/src/widgets/dock_panel.rs`
- `vibe-ui/src/widgets/split_panel.rs`
- `preferences.rs` - Layout persistence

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

*Last Updated: January 2026*
