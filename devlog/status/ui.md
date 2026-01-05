# vibe-ui Framework - Current Status

Custom retained-mode GUI framework for native applications.

**Status:** Core widgets complete, Phase F.4 (Editor Integration) complete with layout switching

---

## Completed Widgets

See [editor-foundation.md](../archive/editor-foundation.md) for completed widgets.

### Recently Completed (January 2026)

| Widget | Status | Notes |
|--------|--------|-------|
| Menu | ✅ Complete | Horizontal menu bar, dropdowns, submenus, separators, shortcuts |
| Popup | ✅ Complete | Context menus, modal support, auto-dismiss |
| SplitPanel | ✅ Complete | Resizable split panes, hover events, cursor icons |
| TabControl | ✅ Complete | Closable tabs, overflow scrolling, tab events |
| Dialog | ✅ Complete | Modal dialogs, draggable, backdrop, keyboard shortcuts |
| DialogManager | ✅ Complete | Dialog lifecycle, stack management, event routing |
| Dropdown | ✅ Complete | Selection widget, expandable options, keyboard navigation |

---

## In Progress: Phase F Docking Widgets

See [phase-f-docking.md](phase-f-docking.md) for detailed implementation plan.

### SplitPanel ✅ COMPLETE

Resizable split container with draggable divider. Implemented in `crates/vibe-ui/src/widgets/split_panel.rs`.

```rust
pub struct SplitPanel {
    direction: SplitDirection,  // Horizontal | Vertical
    ratio: f32,                  // Split position (0.0-1.0)
    first: Option<WidgetHandle>,
    second: Option<WidgetHandle>,
    // ... plus styling and interaction state
}
```

**Implemented Features:**
- Horizontal (left|right) and vertical (top|bottom) splits
- Draggable splitter with hover feedback and grip dots
- Configurable min/max ratio constraints (default 0.1-0.9)
- 24 unit tests covering all functionality

### DockContainer ✅ COMPLETE

Main docking widget using binary split tree layout. Implemented in `crates/vibe-ui/src/widgets/dock_container.rs`.

```rust
pub enum DockNode {
    Split { direction, ratio, first, second },
    Stack { active_index, panels },
    Leaf { panel },
    Empty,
}

pub struct DockLayout {
    pub root: DockNode,
    pub floating: Vec<FloatingPanel>,
}
```

**Implemented Features:**
- Binary split tree layout model with Serialize/Deserialize support
- DockNode with Split (horizontal/vertical), Stack (tabs), Leaf, and Empty variants
- Recursive layout computation from tree structure
- Splitter drag interaction with min/max ratio constraints (0.1-0.9)
- Panel ID → Widget Handle mapping for content rendering
- Hover feedback and resize cursors for splitters
- Tree manipulation (find_panel, remove_panel with automatic cleanup)
- 33 unit tests covering data model and widget functionality

**Completed in Phase F.4:**
- Editor integration with panel registry ✅
- Default layout presets (Standard, Wide Viewport, Debug) ✅
- Layout menu with preset switching ✅

**Next Steps (Phase F.5-F.6):**
- Layout persistence to preferences
- Drag-and-drop panel rearrangement

### TabControl ✅ COMPLETE

Tabbed container widget with full functionality. Implemented in `crates/vibe-ui/src/widgets/tab_control.rs`.

```rust
pub struct TabControl {
    tabs: Vec<Tab>,              // Tab definitions
    active_tab: Option<usize>,   // Currently active tab index
    tab_height: f32,             // Tab bar height
    tab_scroll_offset: f32,      // Scroll for overflow
    // ... plus interaction state and styling
}
```

**Implemented Features:**
- Tab bar with clickable tabs and active indicator
- Closable tabs with × close button (hover highlights in red)
- Overflow scrolling with < > arrow buttons when tabs exceed width
- Mouse wheel horizontal scrolling for tab bar
- TabChangedEvent and TabClosedEvent for handling tab interactions
- `child_bounds()` for proper content widget layout
- HoverLeave event handling for proper hover state reset

---

## Widget Status Summary

| Widget | Status | Priority |
|--------|--------|----------|
| Container | ✅ Complete | - |
| Panel | ✅ Complete | - |
| Text | ✅ Complete | - |
| Button | ✅ Complete | - |
| TextBox | ✅ Complete | - |
| ScrollView | ✅ Complete | - |
| Tree | ✅ Complete | - |
| PropertyGrid | ✅ Complete | - |
| Menu/MenuBar | ✅ Complete | - |
| **SplitPanel** | ✅ Complete | - |
| **TabControl** | ✅ Complete | - |
| **DockContainer** | ✅ Complete | - |
| **Dialog** | ✅ Complete | - |
| **DialogManager** | ✅ Complete | - |
| **Dropdown** | ✅ Complete | - |
| ListView | Stub exists | Low |

---

## Key Files

```
crates/vibe-ui/
├── src/
│   ├── lib.rs               # Public exports
│   ├── widget.rs            # Widget trait
│   ├── handle.rs            # WidgetHandle
│   ├── context.rs           # UiContext
│   ├── event.rs             # Event types
│   ├── layout.rs            # taffy integration
│   ├── draw.rs              # DrawList
│   ├── theme.rs             # Theming
│   ├── render/
│   │   ├── mod.rs
│   │   ├── pipeline.rs      # UiPipeline
│   │   ├── text.rs          # TextRenderer
│   │   └── shaders/ui.wgsl
│   └── widgets/
│       ├── mod.rs
│       ├── container.rs     # ✅ Done
│       ├── panel.rs         # ✅ Done
│       ├── text.rs          # ✅ Done
│       ├── button.rs        # ✅ Done
│       ├── textbox.rs       # ✅ Done
│       ├── scrollview.rs    # ✅ Done
│       ├── tree.rs          # ✅ Done
│       ├── propertygrid.rs  # ✅ Done
│       ├── menu.rs          # ✅ Done
│       ├── dock_panel.rs    # 🔄 Stub → Phase F
│       ├── split_panel.rs   # ✅ Complete
│       ├── dock_container.rs # ✅ Complete
│       ├── tab_control.rs   # ✅ Complete
│       ├── dialog.rs        # ✅ Complete
│       ├── dialog_manager.rs # ✅ Complete
│       ├── dropdown.rs      # ✅ Complete
│       └── list_view.rs     # Stub (low priority)
```

---

## Architecture Notes

### Widget Trait

All widgets implement the `Widget` trait:

```rust
pub trait Widget: Send + Sync + 'static {
    fn base(&self) -> &WidgetBase;
    fn base_mut(&mut self) -> &mut WidgetBase;
    fn measure(&self, ctx: &MeasureContext) -> Size;
    fn arrange(&mut self, ctx: &ArrangeContext, bounds: Rect);
    fn handle_event(&mut self, ctx: &mut EventContext, event: &UiEvent) -> EventResponse;
    fn draw(&self, ctx: &mut DrawContext);

    // Container widgets can override these:
    fn child_bounds(&self, child: WidgetHandle) -> Option<Rect>;  // Custom child layout
    fn cursor_icon(&self) -> CursorIcon;  // Request cursor changes
}
```

**New in January 2026:**
- `child_bounds()` - Allows container widgets (SplitPanel, TabControl) to provide custom bounds for children
- `cursor_icon()` - Allows widgets to request specific cursor icons (resize, pointer, etc.)
- `HoverEnter`/`HoverLeave` events - Proper hover state management when mouse moves between widgets

### Layout System

Uses **Taffy** (CSS Flexbox layout engine) for automatic layout computation.

### Event System

Events propagate through widget tree with `EventResponse`:
- `Ignored` - Continue propagation
- `Handled` - Stop propagation
- `PreventDefault` - Stop + prevent default behavior

### Drawing

Widgets render to `DrawList` via `DrawContext`:
- `rect()`, `rounded_rect()` - Filled shapes
- `rect_outline()` - Outlined shapes
- `text()` - Text rendering
- `push_clip()`, `pop_clip()` - Scissor clipping

---

*Last Updated: January 2026*
