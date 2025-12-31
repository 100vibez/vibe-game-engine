# vibe-ui

A retained-mode GUI framework built on top of `vibe-renderer` for the Vibe Game Engine.

## Overview

`vibe-ui` provides a complete widget system for building editor interfaces and game UI. It renders directly via wgpu, enabling seamless integration with 3D viewports.

## Features

- **Retained Mode**: Widgets maintain state between frames for efficient updates
- **Layout Engine**: CSS Flexbox/Grid layout via `taffy`
- **Text Rendering**: GPU-accelerated text via `glyphon` (TODO)
- **Theming**: Customizable themes with dark/light presets
- **Event System**: Capture/bubble event propagation model

## Architecture

```
┌────────────────────────────────────────┐
│              Application               │
├────────────────────────────────────────┤
│               vibe-ui                  │
│  ┌──────────┐ ┌────────┐ ┌──────────┐ │
│  │ Widgets  │ │ Layout │ │ Renderer │ │
│  │          │ │(taffy) │ │ (wgpu)   │ │
│  └──────────┘ └────────┘ └──────────┘ │
├────────────────────────────────────────┤
│            vibe-renderer               │
├────────────────────────────────────────┤
│                 wgpu                   │
└────────────────────────────────────────┘
```

## Usage

```rust
use vibe_ui::prelude::*;

// Create UI context
let mut ui = UiContext::new();

// Create widgets
let panel = ui.add_widget(
    Panel::new()
        .with_layout(LayoutStyle::new().flex().column().padding_px(8.0))
);

let button = ui.add_child(
    panel,
    Button::new("Click Me")
        .with_layout(LayoutStyle::new().width_px(100.0).height_px(32.0))
);

// Handle events
ui.handle_event(&event);

// Layout
ui.layout(Size::new(window_width, window_height));

// Check interactions
if let Some(btn) = ui.get_mut::<Button>(button) {
    if btn.was_clicked() {
        println!("Button clicked!");
    }
}

// Draw
ui.draw();

// Render draw list to GPU (via UiPipeline - TODO)
```

## Widgets

### Available

| Widget | Description |
|--------|-------------|
| `Container` | Invisible layout container |
| `Panel` | Styled container with background |
| `Text` | Static text label |
| `Button` | Clickable button |

### Planned

| Widget | Description |
|--------|-------------|
| `TextBox` | Single-line text input |
| `ScrollView` | Scrollable container |
| `Tree` | Hierarchical tree view |
| `ListView` | Virtualized list |
| `TabControl` | Tabbed container |
| `SplitPanel` | Resizable split panes |
| `DockPanel` | Dockable panels |

## Theming

```rust
// Use built-in dark theme (default)
let ui = UiContext::new();

// Use light theme
let ui = UiContext::with_theme(Theme::light());

// Customize theme
let mut theme = Theme::dark();
theme.accent = Color::from_hex("#ff6b6b").unwrap();
let ui = UiContext::with_theme(theme);
```

## Layout

Layout uses `taffy` for CSS Flexbox and Grid:

```rust
let layout = LayoutStyle::new()
    .flex()
    .column()
    .gap_px(8.0)
    .padding_px(16.0)
    .width_percent(100.0)
    .height_auto();
```

## Dependencies

- `taffy` - Layout engine
- `glyphon` - Text rendering
- `wgpu` - GPU rendering
- `vibe-renderer` - Rendering infrastructure

## Status

**Phase U - In Progress**

- [x] Widget trait and base types
- [x] Handle system
- [x] Layout style wrapper
- [x] Theme system
- [x] Draw list
- [x] UI context
- [x] Basic widgets (Container, Panel, Text, Button)
- [ ] 2D rendering pipeline
- [ ] glyphon text integration
- [ ] Advanced widgets

## License

MIT OR Apache-2.0
