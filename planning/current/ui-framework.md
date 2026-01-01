# vibe-ui Framework - Current Status

Custom retained-mode GUI framework for native applications.

**Status:** Core widgets complete, advanced widgets pending

---

## Completed Widgets

See [completed/editor-foundation.md](../completed/editor-foundation.md) for completed widgets.

---

## Missing Widgets

| Widget | Status | Needed For |
|--------|--------|------------|
| DockPanel | Not started | Dockable/rearrangeable panels |
| ListView | Stub exists | Virtualized large lists |
| TabControl | Stub exists | Tabbed panel containers |
| SplitPanel | Not started | Resizable panel dividers |
| Menu | Stub exists | Menu bar and dropdowns |
| Popup | Stub exists | Context menus, modals |

---

## Widget Implementation Priority

### High Priority (Editor needs)

1. **Menu** - Needed for File/Edit/View menus
2. **Popup** - Needed for context menus
3. **SplitPanel** - Needed for resizable panel layout

### Medium Priority

4. **DockPanel** - Dockable editor panels
5. **TabControl** - Multiple scenes open

### Lower Priority

6. **ListView** - Large asset lists (can use ScrollView + Tree for now)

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
│       ├── container.rs     # Done
│       ├── panel.rs         # Done
│       ├── text.rs          # Done
│       ├── button.rs        # Done
│       ├── textbox.rs       # Done
│       ├── scrollview.rs    # Done
│       ├── tree.rs          # Done
│       ├── propertygrid.rs  # Done
│       ├── dock_panel.rs    # Stub
│       ├── list_view.rs     # Stub
│       ├── tab_control.rs   # Stub
│       ├── menu.rs          # Stub
│       └── popup.rs         # Stub
```

---

## Implementation Notes

### DockPanel Requirements
- Drag tabs to dock zones (left, right, top, bottom, center)
- Split existing panels
- Tab multiple panels together
- Save/restore layout configuration
- Visual feedback during drag

### Menu Requirements
- Horizontal menu bar
- Dropdown submenus
- Keyboard shortcuts display
- Separators
- Disabled items
- Checkmarks for toggle items

### Popup Requirements
- Position relative to anchor element
- Auto-dismiss on outside click
- Modal vs non-modal modes
- Animation support (fade in/out)

---

*Last Updated: January 2026*
