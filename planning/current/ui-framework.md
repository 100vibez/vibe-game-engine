# vibe-ui Framework - Current Status

Custom retained-mode GUI framework for native applications.

**Status:** Core widgets complete, Menu/Popup complete, docking widgets in progress (Phase F)

---

## Completed Widgets

See [completed/editor-foundation.md](../completed/editor-foundation.md) for completed widgets.

### Recently Completed (January 2026)

| Widget | Status | Notes |
|--------|--------|-------|
| Menu | ✅ Complete | Horizontal menu bar, dropdowns, submenus, separators, shortcuts |
| Popup | ✅ Complete | Context menus, modal support, auto-dismiss |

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

### DockContainer (High Priority)

Main docking widget using binary split tree layout.

```rust
pub enum DockNode {
    Split { direction, ratio, first, second },
    Stack { active_index, panels },
    Leaf { panel },
    Empty,
}
```

**Features:**
- Build layout from tree structure
- Serialize/deserialize layout
- Drop zone detection and preview
- Panel insertion/removal with tree cleanup

### TabControl Enhancement (Medium Priority)

Enhance existing stub for docking integration.

**New Features:**
- Tab drag initiation
- Tab reordering within container
- Close button on tabs
- Overflow scrolling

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
| **SplitPanel** | ✅ Complete | High |
| **DockContainer** | 🔄 Phase F | High |
| **TabControl** | 🔄 Phase F | Medium |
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
│       ├── split_panel.rs   # 🆕 Phase F
│       ├── dock_container.rs # 🆕 Phase F
│       ├── tab_control.rs   # 🔄 Stub → Phase F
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
}
```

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
