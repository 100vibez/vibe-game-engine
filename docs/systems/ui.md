# Vibe UI System Architecture

This document describes the architecture of `vibe-ui`, a custom retained-mode GUI library built on top of `vibe-renderer`.

---

## Overview

`vibe-ui` is a native Rust GUI framework designed specifically for the Vibe Game Engine editor and runtime UI needs. It renders directly via wgpu, eliminating the complexity of mixing webviews with native rendering.

### Design Goals

1. **Unified Rendering** - UI renders through the same wgpu pipeline as the 3D viewport
2. **Retained Mode** - Stateful widget tree for efficient updates (inspired by Fyrox UI)
3. **Flexible Layout** - CSS Flexbox/Grid via `taffy`
4. **High-Quality Text** - GPU-accelerated text via `glyphon`
5. **Editor-First** - Optimized for complex editor interfaces (docking, properties, hierarchy)
6. **Game Runtime** - Can be used for in-game UI (HUD, menus)

---

## Core Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                         Application                              │
├─────────────────────────────────────────────────────────────────┤
│                          vibe-ui                                 │
│  ┌──────────────┐  ┌──────────────┐  ┌──────────────────────┐  │
│  │   Widgets    │  │    Layout    │  │      Rendering       │  │
│  │              │  │   (taffy)    │  │                      │  │
│  │  - Button    │  │              │  │  - 2D Pipeline       │  │
│  │  - TextBox   │  │  - Flexbox   │  │  - Text (glyphon)    │  │
│  │  - Panel     │  │  - Grid      │  │  - Shapes            │  │
│  │  - Tree      │  │  - Absolute  │  │  - Images            │  │
│  │  - Dock      │  │              │  │                      │  │
│  │  - ...       │  │              │  │                      │  │
│  └──────────────┘  └──────────────┘  └──────────────────────┘  │
├─────────────────────────────────────────────────────────────────┤
│                       vibe-renderer                              │
│                    (wgpu abstraction)                            │
├─────────────────────────────────────────────────────────────────┤
│                          wgpu                                    │
└─────────────────────────────────────────────────────────────────┘
```

---

## Widget System

### Widget Trait

Every UI element implements the `Widget` trait:

```rust
pub trait Widget: Send + Sync + 'static {
    /// Returns the unique type ID for this widget type.
    fn type_id(&self) -> TypeId;

    /// Returns the widget's handle (unique identifier).
    fn handle(&self) -> WidgetHandle;

    /// Returns the base widget data (position, size, children, etc.).
    fn base(&self) -> &WidgetBase;
    fn base_mut(&mut self) -> &mut WidgetBase;

    /// Measures the widget's desired size given constraints.
    fn measure(&self, ctx: &MeasureContext) -> Size;

    /// Arranges the widget and its children within the allocated bounds.
    fn arrange(&mut self, ctx: &ArrangeContext, bounds: Rect);

    /// Handles input events (mouse, keyboard, touch).
    fn handle_event(&mut self, ctx: &mut EventContext, event: &UiEvent) -> EventResponse;

    /// Renders the widget to the draw list.
    fn draw(&self, ctx: &mut DrawContext);

    /// Returns custom layout bounds for a child widget.
    /// Container widgets like SplitPanel can override this to provide
    /// custom bounds for children instead of using taffy's computed layout.
    fn child_bounds(&self, child: WidgetHandle) -> Option<Rect> {
        None
    }

    /// Returns the cursor icon this widget wants when hovered.
    /// Widgets can override this to request specific cursors (e.g., resize cursors).
    fn cursor_icon(&self) -> CursorIcon {
        CursorIcon::Default
    }
}
```

### WidgetBase

Common data shared by all widgets:

```rust
pub struct WidgetBase {
    /// Unique handle for this widget instance.
    pub handle: WidgetHandle,

    /// Human-readable name (for debugging).
    pub name: String,

    /// Parent widget handle (None for root).
    pub parent: Option<WidgetHandle>,

    /// Child widget handles.
    pub children: Vec<WidgetHandle>,

    /// Layout properties (taffy node).
    pub layout: LayoutStyle,

    /// Computed layout rectangle (after arrange).
    pub rect: Rect,

    /// Visibility state.
    pub visible: bool,

    /// Whether widget can receive focus.
    pub focusable: bool,

    /// Whether widget is enabled for interaction.
    pub enabled: bool,

    /// Custom user data.
    pub user_data: Option<Box<dyn Any + Send + Sync>>,
}
```

### Widget Handle

Widgets are identified by handles, not references:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WidgetHandle(u64);

impl WidgetHandle {
    pub fn new() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        Self(COUNTER.fetch_add(1, Ordering::Relaxed))
    }

    pub const NONE: Self = Self(0);
}
```

### Widget Storage

Widgets are stored in a flat arena for cache-friendly iteration:

```rust
pub struct UiContext {
    /// All widgets stored by handle.
    widgets: HashMap<WidgetHandle, Box<dyn Widget>>,

    /// Root widget handle.
    root: WidgetHandle,

    /// Currently focused widget.
    focus: Option<WidgetHandle>,

    /// Widget under mouse cursor.
    hover: Option<WidgetHandle>,

    /// Layout engine (taffy).
    layout_engine: TaffyTree,

    /// Text rendering system.
    text_renderer: TextRenderer,

    /// 2D shape renderer.
    shape_renderer: ShapeRenderer,
}
```

---

## Layout System

Layout is handled by `taffy`, a Rust implementation of CSS Flexbox and Grid.

### Layout Style

```rust
pub struct LayoutStyle {
    /// Display mode (Flex, Grid, Block, None).
    pub display: Display,

    /// Position mode (Relative, Absolute).
    pub position: Position,

    /// Size constraints.
    pub width: Dimension,
    pub height: Dimension,
    pub min_width: Dimension,
    pub min_height: Dimension,
    pub max_width: Dimension,
    pub max_height: Dimension,

    /// Flexbox properties.
    pub flex_direction: FlexDirection,
    pub flex_wrap: FlexWrap,
    pub flex_grow: f32,
    pub flex_shrink: f32,
    pub flex_basis: Dimension,
    pub align_items: AlignItems,
    pub align_self: AlignSelf,
    pub justify_content: JustifyContent,

    /// Spacing.
    pub margin: Edges,
    pub padding: Edges,
    pub gap: Size,
}
```

### Layout Process

1. **Measure Phase** - Calculate each widget's intrinsic size
2. **Layout Phase** - taffy computes final positions/sizes
3. **Arrange Phase** - Widgets receive their computed bounds

```rust
impl UiContext {
    pub fn layout(&mut self, available_size: Size) {
        // Build taffy tree from widget hierarchy
        self.sync_taffy_tree();

        // Compute layout
        self.layout_engine.compute_layout(
            self.root_taffy_node,
            taffy::Size {
                width: AvailableSpace::Definite(available_size.width),
                height: AvailableSpace::Definite(available_size.height),
            },
        ).unwrap();

        // Apply computed layout to widgets
        self.apply_layout_recursive(self.root);
    }
}
```

---

## Rendering System

### 2D Render Pipeline

A dedicated pipeline for UI rendering:

```rust
pub struct UiPipeline {
    /// Shape rendering (rectangles, rounded rects, circles).
    shape_pipeline: RenderPipeline,

    /// Image/texture rendering.
    image_pipeline: RenderPipeline,

    /// Text rendering (glyphon).
    text_renderer: TextRenderer,

    /// Vertex buffer for batched shapes.
    vertex_buffer: Buffer,

    /// Index buffer.
    index_buffer: Buffer,
}
```

### Draw List

Widgets emit draw commands to a draw list:

```rust
pub struct DrawList {
    /// Batched draw commands.
    commands: Vec<DrawCommand>,

    /// Clip rectangle stack.
    clip_stack: Vec<Rect>,
}

pub enum DrawCommand {
    /// Filled rectangle with optional rounded corners.
    Rect {
        rect: Rect,
        color: Color,
        corner_radius: f32,
    },

    /// Rectangle outline.
    RectOutline {
        rect: Rect,
        color: Color,
        thickness: f32,
        corner_radius: f32,
    },

    /// Text at position.
    Text {
        text: String,
        position: Vec2,
        font_size: f32,
        color: Color,
    },

    /// Image/texture.
    Image {
        texture: TextureHandle,
        rect: Rect,
        uv: Rect,
        tint: Color,
    },

    /// Push clip rectangle.
    PushClip(Rect),

    /// Pop clip rectangle.
    PopClip,
}
```

### Text Rendering

Text is rendered via `glyphon`:

```rust
pub struct TextRenderer {
    /// Font system (cosmic-text).
    font_system: FontSystem,

    /// Glyph cache.
    swash_cache: SwashCache,

    /// Text atlas for GPU.
    atlas: TextAtlas,

    /// Text renderer.
    renderer: glyphon::TextRenderer,
}

impl TextRenderer {
    pub fn prepare(&mut self, texts: &[PreparedText], device: &Device, queue: &Queue) {
        // Upload glyphs to atlas
    }

    pub fn render<'a>(&'a self, pass: &mut RenderPass<'a>) {
        // Render all prepared text
    }
}
```

---

## Event System

### Event Types

```rust
pub enum UiEvent {
    /// Mouse events.
    MouseMove { position: Vec2 },
    MouseButton { button: MouseButton, state: ButtonState, position: Vec2 },
    MouseWheel { delta: Vec2, position: Vec2 },

    /// Keyboard events.
    KeyDown { key: KeyCode, modifiers: Modifiers },
    KeyUp { key: KeyCode, modifiers: Modifiers },
    CharInput { char: char },

    /// Focus events.
    FocusGained,
    FocusLost,

    /// Hover events.
    HoverEnter,  // Mouse cursor entered the widget
    HoverLeave,  // Mouse cursor left the widget

    /// Touch events (mobile).
    TouchStart { id: u64, position: Vec2 },
    TouchMove { id: u64, position: Vec2 },
    TouchEnd { id: u64, position: Vec2 },
}

/// Cursor icon types for mouse cursor display.
pub enum CursorIcon {
    Default,           // Default arrow cursor
    Text,              // Text selection cursor (I-beam)
    Pointer,           // Pointer/hand cursor for clickable items
    ResizeHorizontal,  // Horizontal resize cursor (left-right)
    ResizeVertical,    // Vertical resize cursor (up-down)
    Move,              // Move/drag cursor (four-way arrow)
    Crosshair,         // Crosshair cursor
    NotAllowed,        // Not allowed / forbidden cursor
    Grab,              // Grab (open hand) cursor
    Grabbing,          // Grabbing (closed hand) cursor
}
```

### Event Propagation

Events follow a capture-bubble pattern:

1. **Capture Phase** - Events travel from root to target
2. **Target Phase** - Target widget handles event
3. **Bubble Phase** - Events travel from target to root

```rust
pub enum EventResponse {
    /// Event was not handled, continue propagation.
    Ignored,

    /// Event was handled, stop propagation.
    Handled,

    /// Event was handled, prevent default behavior.
    PreventDefault,
}
```

### Hit Testing

```rust
impl UiContext {
    pub fn hit_test(&self, position: Vec2) -> Option<WidgetHandle> {
        self.hit_test_recursive(self.root, position)
    }

    fn hit_test_recursive(&self, handle: WidgetHandle, position: Vec2) -> Option<WidgetHandle> {
        let widget = self.widgets.get(&handle)?;
        let base = widget.base();

        if !base.visible || !base.rect.contains(position) {
            return None;
        }

        // Check children in reverse order (top-most first)
        for &child in base.children.iter().rev() {
            if let Some(hit) = self.hit_test_recursive(child, position) {
                return Some(hit);
            }
        }

        Some(handle)
    }
}
```

---

## Core Widgets

### Available Widgets

| Widget | Description |
|--------|-------------|
| `Container` | Basic container with layout |
| `Panel` | Styled container with background |
| `Text` | Static text label |
| `Button` | Clickable button with hover/press states |
| `TextBox` | Single-line text input with cursor and selection |
| `ScrollView` | Scrollable container with scrollbars |
| `Tree` | Hierarchical tree view with expand/collapse |
| `PropertyGrid` | Key-value property editor for inspectors |
| `Menu` / `MenuBar` | Dropdown menus and menu bars with submenus |
| `SplitPanel` | Resizable split panes with draggable splitter |
| `TabControl` | Tabbed container with closable tabs |

### Future Widgets

The following widgets are planned for future development:

- `DockPanel` - Dockable panel system for flexible layouts
- `ListView` - Virtualized list for large datasets
- `NumberInput` - Numeric input with drag-to-adjust
- `Slider` - Value slider control
- `ComboBox` - Dropdown selection
- `ColorPicker` - Color selection dialog
- `CheckBox` - Toggle checkbox

---

## Styling System

### Theme

Global styling via theme:

```rust
pub struct Theme {
    /// Colors.
    pub background: Color,
    pub foreground: Color,
    pub primary: Color,
    pub secondary: Color,
    pub accent: Color,
    pub error: Color,
    pub border: Color,

    /// Typography.
    pub font_family: String,
    pub font_size: f32,
    pub font_size_small: f32,
    pub font_size_large: f32,

    /// Spacing.
    pub spacing_small: f32,
    pub spacing_medium: f32,
    pub spacing_large: f32,

    /// Borders.
    pub border_radius: f32,
    pub border_width: f32,
}
```

### Widget Styles

Per-widget styling:

```rust
pub struct ButtonStyle {
    pub background: Color,
    pub background_hovered: Color,
    pub background_pressed: Color,
    pub background_disabled: Color,
    pub text_color: Color,
    pub border_color: Color,
    pub border_width: f32,
    pub corner_radius: f32,
    pub padding: Edges,
}
```

---

## Integration with vibe-editor

### Editor Application Structure

```rust
pub struct EditorApp {
    /// Window handle.
    window: Window,

    /// wgpu render context.
    render_context: RenderContext,

    /// UI context.
    ui: UiContext,

    /// 3D viewport (renders to texture).
    viewport: Viewport3D,

    /// Editor state.
    state: EditorState,
}

impl EditorApp {
    pub fn render(&mut self) {
        // 1. Render 3D viewport to texture
        self.viewport.render(&self.state.scene);

        // 2. Layout UI
        let size = self.window.inner_size();
        self.ui.layout(Size::new(size.width as f32, size.height as f32));

        // 3. Draw UI (including viewport texture in a panel)
        self.ui.draw();

        // 4. Render to screen
        let output = self.render_context.surface.get_current_texture().unwrap();
        let view = output.texture.create_view(&Default::default());

        let mut encoder = self.render_context.device.create_command_encoder(&Default::default());

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });

            self.ui.render(&mut pass);
        }

        self.render_context.queue.submit(std::iter::once(encoder.finish()));
        output.present();
    }
}
```

### Viewport Widget

A custom widget that displays the 3D viewport texture:

```rust
pub struct ViewportWidget {
    base: WidgetBase,
    texture_handle: TextureHandle,
    camera_controller: OrbitCameraController,
}

impl Widget for ViewportWidget {
    fn handle_event(&mut self, ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        match event {
            UiEvent::MouseMove { position } if ctx.is_dragging() => {
                self.camera_controller.orbit(ctx.drag_delta());
                EventResponse::Handled
            }
            UiEvent::MouseWheel { delta, .. } => {
                self.camera_controller.zoom(delta.y);
                EventResponse::Handled
            }
            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        ctx.draw_image(self.texture_handle, self.base.rect, Rect::UNIT, Color::WHITE);
    }
}
```

---

## Dependencies

| Crate | Purpose | Version |
|-------|---------|---------|
| `taffy` | Layout engine (Flexbox/Grid) | 0.6 |
| `glyphon` | wgpu text rendering | 0.6 |
| `cosmic-text` | Text shaping/layout (via glyphon) | - |
| `wgpu` | GPU rendering | 24.0 |
| `winit` | Windowing | 0.30 |

---

## File Structure

```
crates/vibe-ui/
├── Cargo.toml
├── README.md
├── src/
│   ├── lib.rs              # Public exports
│   ├── context.rs          # UiContext
│   ├── widget.rs           # Widget trait and WidgetBase
│   ├── handle.rs           # WidgetHandle
│   ├── event.rs            # Event types
│   ├── layout.rs           # taffy integration
│   ├── draw.rs             # DrawList and DrawCommand
│   ├── theme.rs            # Theming system
│   ├── render/
│   │   ├── mod.rs
│   │   ├── pipeline.rs     # UI render pipeline
│   │   ├── shapes.rs       # Shape rendering
│   │   └── text.rs         # glyphon integration
│   └── widgets/
│       ├── mod.rs
│       ├── container.rs
│       ├── panel.rs
│       ├── text.rs
│       ├── button.rs
│       ├── textbox.rs
│       ├── scrollview.rs
│       ├── tree.rs
│       ├── listview.rs
│       ├── tabcontrol.rs
│       ├── splitpanel.rs
│       ├── dockpanel.rs
│       └── ...
```

---

## Usage Example

### Basic UI Setup

```rust
use vibe_ui::prelude::*;

// Create UI context
let mut ui = UiContext::new(&device, &queue, surface_format);

// Create a button
let button = ui.add_widget(Button::new("Click Me"));

// Create a panel with the button as a child
let panel = ui.add_widget(
    Panel::new()
        .with_layout(LayoutStyle::new().padding(10.0))
);
ui.add_child(panel, button);

// In your render loop:
ui.handle_event(&event);  // Handle input
ui.layout(window_size);   // Compute layout
ui.render(&mut render_pass);  // Draw UI
```

### Creating Custom Widgets

To create a custom widget, implement the `Widget` trait:

```rust
pub struct MyWidget {
    base: WidgetBase,
    // Your widget state here
}

impl Widget for MyWidget {
    impl_widget_base!(MyWidget);

    fn measure(&self, ctx: &MeasureContext) -> Size {
        Size::new(100.0, 50.0)  // Desired size
    }

    fn handle_event(&mut self, ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        match event {
            UiEvent::MouseButton { button, state, .. } => {
                // Handle click
                EventResponse::Handled
            }
            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        ctx.rect(self.base.rect, ctx.theme.background);
        ctx.text("Hello", self.base.rect.position(), ctx.theme.font_size, ctx.theme.foreground);
    }
}
```

---

*Last Updated: January 2026*
