# Editor Roadmap

Future development phases for the visual editor.

---

## Phase C: Context Menus & Popups

**Goal:** Right-click context menus throughout editor.

| Task | Priority |
|------|----------|
| Complete Menu widget in vibe-ui | High |
| Complete Popup widget in vibe-ui | High |
| Hierarchy panel context menu (create, delete, rename, duplicate) | High |
| Viewport context menu (create entity at position) | Medium |
| Asset browser context menu (open, rename, delete) | Medium |
| Entity creation submenu (cube, sphere, capsule, light, camera) | Medium |

**Files to create/modify:**
- `vibe-ui/src/widgets/menu.rs`
- `vibe-ui/src/widgets/popup.rs`
- `context_menu.rs` - Editor-specific menus

---

## Phase D: Advanced Layout (DockPanel)

**Goal:** Dockable, rearrangeable editor panels.

| Task | Priority |
|------|----------|
| Implement DockPanel widget in vibe-ui | High |
| Implement SplitPanel for resizable dividers | High |
| Allow panel drag/drop to dock zones | Medium |
| Tab multiple panels together | Medium |
| Save/restore panel layout in preferences | Low |
| Default layouts (standard, wide viewport, debug) | Low |

**Files to create:**
- `vibe-ui/src/widgets/dock_panel.rs`
- `vibe-ui/src/widgets/split_panel.rs`
- `preferences.rs` - Layout persistence

---

## Phase E: Editor Polish

**Goal:** Production-quality editor experience.

| Task | Priority |
|------|----------|
| File dialogs for Open/Save using rfd crate | High |
| Dirty state indicator in window title | High |
| Recent files list in File menu | Medium |
| Autosave functionality (every N minutes) | Medium |
| Multi-selection support (Shift+click, Ctrl+click) | Medium |
| Copy/paste entities (Ctrl+C, Ctrl+V) | Medium |
| Duplicate entity (Ctrl+D) | Medium |
| Delete confirmation dialog | Low |

---

## Phase F: Play Mode Enhancement

**Goal:** Test gameplay in editor.

| Task | Priority |
|------|----------|
| Spawn scene into ECS World on Play | High |
| Run game systems (physics, scripts) | High |
| Game camera vs editor camera switching | High |
| Frame stepping (advance one frame) | Medium |
| Debug visualization (colliders, velocities) | Medium |
| Console panel for logs during play | Low |

---

## Phase G: Advanced Features (Future)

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
