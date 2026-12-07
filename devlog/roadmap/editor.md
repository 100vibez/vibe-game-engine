# Editor Roadmap

Future development phases for the visual editor.

---

## Completed Phases

### Phase A-E: Core Editor (December 2025 - January 2026)

All foundational features complete:
- Undo/redo integration with per-scene command history
- Asset browser with thumbnails, drag-drop, search
- Context menus throughout editor
- Application menu bar (File/Edit/Window/Help)
- Editor polish (file dialogs, dirty state, recent files, autosave, multi-selection, copy/paste, preferences)

### Phase F: Docking Layout System (January 2026)

| Component | Status |
|-----------|--------|
| SplitPanel widget | Complete |
| TabControl widget | Complete |
| DockContainer widget | Complete |
| Panel registry | Complete |
| Default layouts (Standard/Wide/Debug) | Complete |
| Layout persistence | Complete |
| Window menu integration | Complete |

### Phase G: Multi-Scene Editing (January 2026)

| Feature | Status |
|---------|--------|
| SceneManager for multiple open scenes | Complete |
| Per-scene selection, dirty, undo/redo | Complete |
| Scene tab bar | Complete |
| Tab switching and closing | Complete |
| Double-click scenes in Asset Browser | Complete |
| Ctrl+Tab scene cycling | Complete |

### Phase H: Project System (January 2026)

| Feature | Status |
|---------|--------|
| Project creation wizard | Complete |
| Project browser dialog | Complete |
| Asset registry integration | Complete |
| Recent projects tracking | Complete |

---

## In Progress

### Phase I: Editor Polish & Stability

| Task | Priority | Status |
|------|----------|--------|
| Confirm save dialog | Medium | Complete |
| 3D mesh thumbnails | Medium | Complete |
| Tab drag reordering | Low | Not started |
| Per-scene camera memory | Low | Not started |

---

## Future Phases

### Phase J: Play Mode Enhancement

| Task | Priority |
|------|----------|
| Spawn scene into ECS World on Play | High |
| Run game systems (physics, scripts) | High |
| Game camera vs editor camera switching | High |
| Frame stepping (advance one frame) | Medium |
| Debug visualization (colliders, velocities) | Medium |

### Phase K: Advanced Features

| Feature | Description |
|---------|-------------|
| Instances of scenes | A scene placed inside a scene, with its own changes |
| Material editor | Visual shader/material editing |
| Animation editor | Timeline-based animation |
| Terrain editor | Heightmap-based terrain |
| Particle editor | Visual particle system editing |
| Script editor | Code editing with hot reload |

---

## Architecture Reference

### Current Layout Structure

```
┌──────────────────────────────────────────────────────────────┐
│ Menu Bar                                                      │
├──────────────────────────────────────────────────────────────┤
│ Toolbar                                                       │
├────────────┬─────────────────────────────────┬───────────────┤
│ Hierarchy  │ [Scene1*] [Scene2] [Scene3]     │               │
│            ├─────────────────────────────────┤   Inspector   │
│            │                                 │               │
├────────────┤         Viewport                │               │
│            │                                 │               │
│   Assets   ├─────────────────────────────────┤               │
│            │         Console                 │               │
└────────────┴─────────────────────────────────┴───────────────┘
```

### Panel Registry

| Panel ID | Title | Closable |
|----------|-------|----------|
| `hierarchy` | Scene Hierarchy | No |
| `assets` | Asset Browser | No |
| `viewport` | Viewport | No |
| `inspector` | Inspector | No |
| `console` | Console | Yes |

---

*Last Updated: January 2026*
