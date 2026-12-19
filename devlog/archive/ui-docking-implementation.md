# Phase F: Advanced Layout (Docking Panel System)

> **Historical record.** This layout code belonged to the retired `vibe-ui` toolkit.
> See [the current editor layout](../../docs/editor/user-interface.md) and [docking requirement](../../docs/requirements/editor/REQ-EDITOR-002.md). [Archive index](README.md)

**Status:** Phase F.5 Complete - Layout persistence to preferences
**Priority:** High
**Estimated Complexity:** High

---

## Overview

Implement a flexible docking panel system for the Vibe Editor, allowing users to resize, rearrange, and customize their workspace layout. This replaces the current hardcoded fixed-size panel layout.

## Goals

1. **Resizable panels** - Drag splitters to resize any panel
2. **Dockable panels** - Drag panels to dock at edges or create tabs
3. **Persistent layouts** - Save/restore workspace configurations
4. **Default layouts** - Pre-configured layouts (Standard, Wide Viewport, Debug)

---

## Architecture

### Data Model: Binary Split Tree

The layout is represented as a binary tree where:
- **Split nodes** divide space horizontally or vertically
- **Stack nodes** group panels as tabs
- **Leaf nodes** contain actual panel content

```rust
/// Unique identifier for a panel
pub type PanelId = String;

/// Direction of a split
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum SplitDirection {
    Horizontal,  // Left | Right
    Vertical,    // Top | Bottom
}

/// A node in the dock layout tree
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum DockNode {
    /// Split into two children
    Split {
        direction: SplitDirection,
        ratio: f32,  // 0.0-1.0, position of splitter
        first: Box<DockNode>,
        second: Box<DockNode>,
    },
    /// Multiple panels as tabs
    Stack {
        active_index: usize,
        panels: Vec<PanelId>,
    },
    /// Single panel
    Leaf {
        panel: PanelId,
    },
    /// Empty placeholder
    Empty,
}

/// Root layout configuration
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DockLayout {
    pub root: DockNode,
    pub floating: Vec<FloatingPanel>,
}

/// A floating (undocked) panel
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FloatingPanel {
    pub panel: PanelId,
    pub bounds: Rect,
}
```

### Panel Registry

Panels are registered by ID and resolved at runtime:

```rust
/// Panel definition
pub struct PanelDef {
    pub id: PanelId,
    pub title: String,
    pub icon: Option<String>,
    pub min_size: Size,
    pub default_size: Size,
    pub closable: bool,
}

/// Panel registry
pub struct PanelRegistry {
    panels: HashMap<PanelId, PanelDef>,
    factories: HashMap<PanelId, Box<dyn Fn() -> Box<dyn Widget>>>,
}
```

### Default Editor Panels

| Panel ID | Title | Default Location |
|----------|-------|------------------|
| `hierarchy` | Scene Hierarchy | Left, Top |
| `assets` | Asset Browser | Left, Bottom |
| `viewport` | Viewport | Center |
| `inspector` | Inspector | Right |
| `console` | Console | Bottom |

---

## Implementation Phases

### Phase F.1: SplitPanel Widget ✅ COMPLETE

**Goal:** Basic resizable split container.

#### New File: `crates/vibe-ui/src/widgets/split_panel.rs`

```rust
pub struct SplitPanel {
    base: WidgetBase,
    direction: SplitDirection,
    ratio: f32,
    first: Option<WidgetHandle>,
    second: Option<WidgetHandle>,
    // Interaction state
    splitter_dragging: bool,
    splitter_hovered: bool,
    drag_start_ratio: f32,
    // Configuration
    min_ratio: f32,  // Default 0.1
    max_ratio: f32,  // Default 0.9
    splitter_size: f32,  // Default 4.0
}
```

**Implemented Features:**

| Feature | Description | Status |
|---------|-------------|--------|
| Split directions | Horizontal (left\|right) and Vertical (top\|bottom) | ✅ Complete |
| Draggable splitter | Drag to resize with real-time updates | ✅ Complete |
| Hover feedback | Splitter highlights on hover with grip dots | ✅ Complete |
| Cursor icons | `cursor_icon()` returns resize cursors | ✅ Complete |
| Min/max constraints | Configurable ratio limits (default 10%-90%) | ✅ Complete |
| Child layout | `child_bounds()` for proper child widget layout | ✅ Complete |
| Hover events | HoverLeave handling for state reset | ✅ Complete |
| Unit tests | 24 tests covering all functionality | ✅ Complete |
| SplitRatioChangedEvent | Event emitted when ratio changes | ✅ Complete |

**Splitter Behavior:**
- 4px wide clickable area (visual 2px line)
- Cursor changes to resize cursor on hover (via `cursor_icon()`)
- Drag updates ratio in real-time
- Ratio clamped to min/max (default 10%-90%)
- HoverLeave event resets hover state when mouse moves to child

---

### Phase F.2: TabControl Widget ✅ COMPLETE

**Goal:** Full-featured tab container widget for docking use.

#### Implemented: `crates/vibe-ui/src/widgets/tab_control.rs`

**Implemented Features:**

| Feature | Description | Status |
|---------|-------------|--------|
| Tab bar | Clickable tabs with active indicator | ✅ Complete |
| Tab close button | × button on closable tabs (red highlight on hover) | ✅ Complete |
| Overflow scrolling | < > arrow buttons when tabs exceed width | ✅ Complete |
| Mouse wheel scroll | Horizontal scroll with mouse wheel | ✅ Complete |
| Tab events | `TabChangedEvent`, `TabClosedEvent` | ✅ Complete |
| Child layout | `child_bounds()` for proper content widget layout | ✅ Complete |
| Hover handling | `HoverLeave` event handling for state reset | ✅ Complete |

**Pending for docking integration:**

| Feature | Description | Status |
|---------|-------------|--------|
| Tab drag initiation | Detect drag start on tab header | Future |
| Tab reordering | Drag tabs within same container | Future |

---

### Phase F.3: DockContainer Widget ✅ COMPLETE

**Goal:** Main docking container that manages layout tree.

**Implemented:** `crates/vibe-ui/src/widgets/dock_container.rs` (~1200 lines)

```rust
pub struct DockContainer {
    base: WidgetBase,
    layout: DockLayout,
    panel_widgets: HashMap<PanelId, WidgetHandle>,
    node_layouts: HashMap<Vec<bool>, NodeLayout>,
    // Interaction state
    dragging_splitter: Option<SplitterId>,
    hover_splitter: Option<SplitterId>,
    // Future: drag-drop docking
    dragging_panel: Option<PanelId>,
    drop_preview: Option<DropZone>,
    // Styling
    background: Option<Color>,
    splitter_color: Option<Color>,
    splitter_hover_color: Option<Color>,
}
```

**Completed Features:**

| Feature | Status | Notes |
|---------|--------|-------|
| DockNode tree structure | ✅ | Split, Stack, Leaf, Empty variants |
| DockLayout with floating panels | ✅ | Serialize/Deserialize support |
| Recursive layout computation | ✅ | Path-based node addressing |
| Splitter hit testing | ✅ | With margin for easier clicking |
| Splitter drag interaction | ✅ | Real-time ratio updates |
| Panel ID → WidgetHandle mapping | ✅ | `set_panel_widget()`, `panel_widget()` |
| Tree manipulation | ✅ | `find_panel()`, `remove_panel()` with cleanup |
| Child bounds for content | ✅ | `child_bounds()` for panel content |
| Cursor icons | ✅ | Resize cursors on splitter hover |
| Unit tests | ✅ | 33 tests covering all functionality |

**Deferred to Phase F.6:**
- Drop zone detection and visual preview
- Drag-drop panel rearrangement

---

### Phase F.4: Editor Integration ✅ COMPLETE

**Goal:** Integrate docking into Vibe Editor.

**Implemented:**

| Feature | Status | Notes |
|---------|--------|-------|
| Layout module structure | ✅ | `layout/mod.rs`, panel_registry, default_layouts, layout_manager |
| Panel registry | ✅ | 5 panels: hierarchy, assets, viewport, inspector, console |
| Default layouts | ✅ | Standard, WideViewport, Debug presets |
| LayoutManager | ✅ | Current layout, preset switching, modified tracking |
| ui_builder migration | ✅ | Migrated from SplitPanel to DockContainer |
| Layout menu | ✅ | Window > Layout submenu with preset switching |
| Viewport transparency | ✅ | 3D grid renders through dock layout |

#### Updates to: `crates/vibe-editor/src/`

**New Module:** `layout/`

```
crates/vibe-editor/src/layout/
├── mod.rs           # Layout module exports
├── panel_registry.rs # Panel definitions and factories
├── default_layouts.rs # Standard, Wide, Debug layouts
└── layout_manager.rs  # Layout state and operations
```

**Panel Registry:**

```rust
pub fn register_panels(registry: &mut PanelRegistry) {
    registry.register(PanelDef {
        id: "hierarchy".into(),
        title: "Scene Hierarchy".into(),
        min_size: Size::new(150.0, 100.0),
        default_size: Size::new(220.0, 300.0),
        closable: false,
    });
    // ... other panels
}
```

**Default Layout (Standard):**

```rust
pub fn standard_layout() -> DockLayout {
    DockLayout {
        root: DockNode::Split {
            direction: SplitDirection::Horizontal,
            ratio: 0.2,  // Left panel 20%
            first: Box::new(DockNode::Split {
                direction: SplitDirection::Vertical,
                ratio: 0.5,
                first: Box::new(DockNode::Leaf { panel: "hierarchy".into() }),
                second: Box::new(DockNode::Leaf { panel: "assets".into() }),
            }),
            second: Box::new(DockNode::Split {
                direction: SplitDirection::Horizontal,
                ratio: 0.75,  // Center 75% of remaining
                first: Box::new(DockNode::Split {
                    direction: SplitDirection::Vertical,
                    ratio: 0.7,
                    first: Box::new(DockNode::Leaf { panel: "viewport".into() }),
                    second: Box::new(DockNode::Leaf { panel: "console".into() }),
                }),
                second: Box::new(DockNode::Leaf { panel: "inspector".into() }),
            }),
        },
        floating: vec![],
    }
}
```

**ui_builder.rs Changes:**

```rust
// Before: Hardcoded nested containers
// After: Single DockContainer with layout

pub fn build_ui(&mut self) {
    // ... toolbar and menu bar unchanged ...

    // Main content area now uses DockContainer
    let dock_container = DockContainer::new()
        .with_layout(self.layout_manager.current_layout())
        .with_panel_factory(|id| self.create_panel(id));

    self.dock_container = Some(self.ui.add_child(content_area, dock_container));
}
```

---

### Phase F.5: Layout Persistence ✅ COMPLETE

**Goal:** Save and restore layouts across editor sessions.

#### Implemented: `crates/vibe-editor/src/preferences.rs`

```rust
#[derive(Serialize, Deserialize)]
pub struct EditorPreferences {
    // Existing fields...

    /// Current dock layout (serialized tree)
    #[serde(default)]
    pub dock_layout: Option<DockLayout>,

    /// Active layout preset (if using a preset)
    #[serde(default)]
    pub layout_preset: Option<LayoutPreset>,
}
```

**Implemented Features:**

| Feature | Description | Status |
|---------|-------------|--------|
| Load on startup | Restore layout from preferences.json | ✅ Complete |
| Preset persistence | Save/restore active preset by name | ✅ Complete |
| Custom layout persistence | Save full DockLayout tree when modified | ✅ Complete |
| Save on preset change | Persist immediately when switching layouts | ✅ Complete |
| Save on app close | Sync splitter changes before exit | ✅ Complete |
| Fallback to default | Use Standard preset if no saved layout | ✅ Complete |

**Implementation Details:**

- `LayoutPreset` made serializable with serde (`#[serde(rename_all = "lowercase")]`)
- `EditorPreferences` stores either a preset name OR a full layout (not both)
- `create_layout_manager()` loads layout from preferences on app startup
- `sync_dock_layout_to_manager()` copies current DockContainer state to LayoutManager
- `save_preferences()` persists layout along with window geometry on exit

**Deferred to Future:**

| Operation | Description |
|-----------|-------------|
| Named layouts | Window > Save Layout As... |
| Layout management | Window > Manage Layouts... |

---

### Phase F.6: Drag-and-Drop Docking (Week 3-4)

**Goal:** Full drag-and-drop panel rearrangement.

**Drag Sources:**
- Tab header in TabPanel
- Panel title bar

**Drop Targets:**
- Container edges (dock to edge)
- Panel edges (split panel)
- Panel center (create tab group)
- Outside window (create floating panel - future)

**Visual Feedback:**

```rust
/// Drop zone overlay rendering
fn draw_drop_zones(&self, ctx: &mut DrawContext) {
    if let Some(zone) = &self.drop_preview {
        let rect = self.calculate_drop_rect(zone);
        let color = Color::new(0.2, 0.5, 1.0, 0.3);  // Blue overlay
        ctx.rect(rect, color);
        ctx.rect_outline(rect, Color::new(0.2, 0.5, 1.0, 0.8), 2.0);
    }
}
```

---

## File Summary

### New Files

| File | Purpose |
|------|---------|
| `vibe-ui/src/widgets/split_panel.rs` | Resizable split container |
| `vibe-ui/src/widgets/dock_container.rs` | Main docking widget |
| `vibe-editor/src/layout/mod.rs` | Layout module |
| `vibe-editor/src/layout/panel_registry.rs` | Panel definitions |
| `vibe-editor/src/layout/default_layouts.rs` | Preset layouts |
| `vibe-editor/src/layout/layout_manager.rs` | Layout operations |

### Modified Files

| File | Changes |
|------|---------|
| `vibe-ui/src/widgets/mod.rs` | Export new widgets |
| `vibe-ui/src/widgets/tab_control.rs` | Drag support, close buttons |
| `vibe-ui/src/lib.rs` | Export new types |
| `vibe-editor/src/app/ui_builder.rs` | Use DockContainer |
| `vibe-editor/src/app/mod.rs` | Layout manager integration |
| `vibe-editor/src/preferences.rs` | Layout persistence |

---

## Testing Strategy

### Unit Tests

- SplitPanel ratio clamping
- DockNode tree operations (insert, remove, cleanup)
- Layout serialization round-trip
- Drop zone hit testing

### Integration Tests

- Build layout from tree, verify widget structure
- Drag splitter, verify ratio updates
- Save/load layout, verify restoration

### Manual Testing

- Resize all panels
- Drag tabs between containers
- Reset to default layout
- Close and reopen panels via Window menu

---

## Success Criteria

1. All panels resizable via splitter drag
2. Panels can be rearranged via drag-and-drop
3. Layout persists across editor sessions
4. Window menu shows/hides individual panels
5. "Reset Layout" restores default configuration
6. No visual glitches during resize/drag operations
7. Minimum panel sizes enforced

---

## Dependencies

- Existing: taffy (layout engine), serde (serialization)
- No new external dependencies required

---

## Risks and Mitigations

| Risk | Mitigation |
|------|------------|
| Complex tree operations | Thorough unit tests for edge cases |
| Layout deserialization errors | Validate on load, fall back to default |
| Performance with many panels | Lazy widget creation, efficient hit testing |
| Drag-drop UX complexity | Start simple, iterate based on feedback |

---

*Created: January 2026*
