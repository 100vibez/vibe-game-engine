# Editor Foundation (Completed)

Native editor shell and vibe-ui core widgets completed in December 2025.

---

## Decision: Native vs Tauri

**Tauri approach abandoned** - Mixing wgpu native rendering with Tauri webview proved problematic on macOS. Decision made to build custom native UI library (vibe-ui) based on vibe-renderer.

---

## vibe-ui Framework - Core Widgets

Custom retained-mode GUI framework using taffy (layout) and glyphon (text).

| Widget | Description | Location |
|--------|-------------|----------|
| Container | Layout-only container (flexbox) | `widgets/container.rs` |
| Panel | Styled container with background/border | `widgets/panel.rs` |
| Text | Static text label | `widgets/text.rs` |
| Button | Interactive clickable button | `widgets/button.rs` |
| TextBox | Single-line text input with cursor/selection | `widgets/textbox.rs` |
| ScrollView | Scrollable container with scrollbars | `widgets/scrollview.rs` |
| Tree | Hierarchical view with expand/collapse | `widgets/tree.rs` |
| PropertyGrid | Inspector-style property editor with sections | `widgets/propertygrid.rs` |

### Infrastructure

| Component | Description | Location |
|-----------|-------------|----------|
| Widget trait | Base trait for all widgets | `widget.rs` |
| WidgetHandle | Unique widget identifiers | `handle.rs` |
| UiContext | Widget storage and management | `context.rs` |
| Event system | Mouse, keyboard, focus events | `event.rs` |
| Layout (taffy) | CSS Flexbox layout engine | `layout.rs` |
| DrawList | Batched rendering commands | `draw.rs` |
| Theme | Dark/light theme support | `theme.rs` |
| 2D pipeline | WGSL shader with rounded rect SDF | `render/pipeline.rs` |
| Text rendering | glyphon integration with HiDPI | `render/text.rs` |

---

## vibe-editor - Basic Shell

Native winit+wgpu editor application.

| Feature | Description | Location |
|---------|-------------|----------|
| Application shell | Native winit+wgpu window with event loop | `app/mod.rs` |
| Editor state | Scene, selection, dirty state, undo stacks | `state.rs` |
| 3D viewport | OrbitCamera with orbit/pan/zoom controls | `viewport.rs` |
| Grid rendering | XZ plane grid with colored axis lines | `grid.rs` |
| Entity picking | Ray casting with AABB intersection | `picking.rs` |
| Entity renderer | Colored cubes with basic lighting | `entity_renderer.rs` |
| Transform gizmos | Translate/rotate/scale with visual handles | `gizmo.rs` |
| Hierarchy panel | Tree widget with selection sync | `panels/mod.rs` |
| Inspector panel | PropertyGrid for entity/transform/components | `panels/inspector.rs` |
| Scene operations | New, open, save scene files | `state.rs` |
| Play mode | Play/pause/stop with state preservation | `state.rs` |
| Command pattern | Undo/redo command infrastructure | `commands/` |
| Undo/Redo integration | CommandHistory wired to EditorApp | `app/mod.rs` |
| Asset browser types | AssetType, AssetEntry, events defined | `panels/asset_browser/` |

### Keyboard Shortcuts

| Key | Action |
|-----|--------|
| W | Translate gizmo mode |
| E | Rotate gizmo mode |
| R | Scale gizmo mode |
| Q | No gizmo (select only) |
| F | Focus on selected entity |
| T | Load test scene |
| N | New scene |
| Delete | Delete selected entity (undoable) |
| Space | Toggle play mode |
| P | Pause/resume (in play mode) |
| Ctrl+Z / Cmd+Z | Undo last action |
| Ctrl+Y / Cmd+Shift+Z | Redo last undone action |

---

## Architecture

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
*Updated: January 2026 - Added undo/redo integration*
