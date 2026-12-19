# Editor Foundation (Completed)

> **Historical record.** This was the original editor built with `vibe-ui`.
> See [why the editor moved to egui](../../docs/decisions/ADR-0002-editor-ui-toolkit.md) and [how it works today](../status/editor.md). [Archive index](README.md)

Native editor shell and vibe-ui core widgets completed in December 2025.

---

## Decision: Native vs Tauri

**Tauri approach abandoned** - Mixing wgpu native rendering with Tauri webview proved problematic on macOS. Decision made to build custom native UI library (vibe-ui) based on vibe-renderer.

---

## vibe-ui Framework - Core Widgets

Custom retained-mode GUI framework using taffy (layout) and glyphon (text).

| Widget | Description |
|--------|-------------|
| Container | Layout-only container (flexbox) |
| Panel | Styled container with background/border |
| Text | Static text label |
| Button | Interactive clickable button |
| TextBox | Single-line text input with cursor/selection |
| ScrollView | Scrollable container with scrollbars |
| Tree | Hierarchical view with expand/collapse |
| PropertyGrid | Inspector-style property editor with sections |
| SplitPanel | Resizable split container |
| TabControl | Tabbed container with close buttons |
| DockContainer | Dockable panel layout system |
| MenuBar | Application menu bar |
| Menu | Dropdown menu with submenus |

### Infrastructure

| Component | Description |
|-----------|-------------|
| Widget trait | Base trait for all widgets |
| WidgetHandle | Unique widget identifiers |
| UiContext | Widget storage and management |
| Event system | Mouse, keyboard, focus events |
| Layout (taffy) | CSS Flexbox layout engine |
| DrawList | Batched rendering commands |
| Theme | Dark/light theme support |
| 2D pipeline | WGSL shader with rounded rect SDF |
| Text rendering | glyphon integration with HiDPI |

---

## vibe-editor - Basic Shell

Native winit+wgpu editor application.

| Feature | Description |
|---------|-------------|
| Application shell | Native winit+wgpu window with event loop |
| 3D viewport | OrbitCamera with orbit/pan/zoom controls |
| Grid rendering | XZ plane grid with colored axis lines |
| Entity picking | Ray casting with AABB intersection |
| Entity renderer | Colored cubes with basic lighting |
| Transform gizmos | Translate/rotate/scale with visual handles |
| Hierarchy panel | Tree widget with selection sync |
| Inspector panel | PropertyGrid for entity/transform/components |
| Scene operations | New, open, save scene files |
| Play mode | Play/pause/stop with state preservation |
| Command pattern | Undo/redo command infrastructure |

### Keyboard Shortcuts (Original)

| Key | Action |
|-----|--------|
| W | Translate gizmo mode |
| E | Rotate gizmo mode |
| R | Scale gizmo mode |
| Q | No gizmo (select only) |
| F | Focus on selected entity |
| T | New scene |
| Delete | Delete selected entity (undoable) |
| Space | Toggle play mode |
| P | Pause/resume (in play mode) |
| Ctrl+Z / Cmd+Z | Undo last action |
| Ctrl+Y / Cmd+Shift+Z | Redo last undone action |

---

## Architecture (December 2025)

```
┌─────────────────────────────────────────────────────────────┐
│                      vibe-editor                             │
├─────────────────────────────────────────────────────────────┤
│  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────┐   │
│  │ Toolbar  │  │Hierarchy │  │ Viewport │  │Inspector │   │
│  └──────────┘  └──────────┘  └──────────┘  └──────────┘   │
├─────────────────────────────────────────────────────────────┤
│                        vibe-ui                               │
│            (Widget system, Layout, Rendering)                │
├─────────────────────────────────────────────────────────────┤
│    vibe-scene     vibe-renderer      vibe-core              │
│  (Scene format)   (3D rendering)    (ECS, transforms)       │
├─────────────────────────────────────────────────────────────┤
│                    winit + wgpu                              │
└─────────────────────────────────────────────────────────────┘
```

---

## Running the Editor

```bash
cargo run -p vibe-editor

# With debug logging
RUST_LOG=debug cargo run -p vibe-editor
```

---

*Completed: December 2025*
*Note: Architecture evolved significantly in January 2026 - see status/editor.md for current state*
