# UI Framework

`vibe-ui` is a retained-mode widget library. Widgets live in a tree owned by a `UiContext`, [taffy](https://github.com/DioxusLabs/taffy) computes their layout, and they draw into a list of commands that is rendered with `wgpu`. Text is rendered with [glyphon](https://github.com/grovesNL/glyphon).

This page describes what the crate does today. It was built for the editor and covers what the editor needed. The editor has moved to egui ([ADR-0002](../decisions/ADR-0002-editor-ui-toolkit.md)) and no longer uses this crate, which is to be removed when the engine's debug overlay has its own text drawing. Read [Not working yet](#not-working-yet) before using it for anything else.

The crate is not connected to the engine. A game built with `Game` has no `UiContext`, and there is no UI plugin. The engine uses only `DrawList` and `TextRenderer`, to draw the lines of its `DebugOverlay`. No program uses the widgets any more; a host drives them by hand as shown below.

## Building a tree

```rust,no_run
use vibe_ui::layout::{Dimension, LayoutStyle};
use vibe_ui::prelude::*;

let mut ui = UiContext::new();

let root = ui.add_widget(
    Container::new().with_name("Root").with_layout(
        LayoutStyle::new()
            .flex()
            .column()
            .width(Dimension::percent(1.0))
            .height(Dimension::percent(1.0)),
    ),
);
ui.set_root(root);

let toolbar = ui.add_child(
    root,
    Panel::new().with_corner_radius(0.0).with_layout(
        LayoutStyle::new()
            .flex()
            .row()
            .width(Dimension::percent(1.0))
            .height_px(34.0)
            .padding_horizontal_px(12.0)
            .gap_px(12.0)
            .items_center(),
    ),
);

let play = ui.add_child(
    toolbar,
    Button::new("Play").with_layout(LayoutStyle::new().width_px(50.0).height_px(22.0)),
);
ui.add_child(toolbar, Text::new("Ready"));
```

`add_widget` and `add_child` return a `WidgetHandle`, a copyable identifier. The first widget added becomes the root unless `set_root` names another.

| `UiContext` method | Purpose |
|---|---|
| `new()`, `with_theme(theme)` | Create a context. The default theme is `Theme::dark()` |
| `add_widget(widget)` | Add a widget without a parent |
| `add_child(parent, widget)` | Add a widget under `parent` |
| `set_parent(child, parent)` | Attach an existing widget |
| `remove_widget(handle)` | Remove one widget. Its children are not removed |
| `get::<W>(handle)`, `get_mut::<W>(handle)` | Borrow a widget as its concrete type |
| `widget(handle)`, `widget_mut(handle)` | Borrow a widget as `dyn Widget` |
| `set_root(handle)`, `root()` | The widget where layout, drawing and hit testing start |
| `layout(size)` | Compute every widget's rectangle |
| `handle_event(&event)` | Deliver one input event |
| `draw()` | Rebuild the draw list |
| `draw_list()`, `draw_list_mut()` | The commands produced by `draw()` |
| `hit_test(position)` | The deepest visible widget at a point |
| `focus()`, `set_focus(Some(handle))` | The widget that receives key events |
| `cursor()` | The cursor icon the hovered widget asks for |
| `theme()`, `set_theme(theme)` | The current theme |

## Layout

Each widget has a `LayoutStyle`, a builder over a taffy style. Set it with the widget's `with_layout` method.

| Group | Methods |
|---|---|
| Display | `flex()`, `grid()`, `hidden()` |
| Direction | `row()`, `column()`, `wrap()` |
| Size | `width_px`, `height_px`, `width_percent`, `height_percent`, `width`, `height`, `size`, `min_width`, `min_height`, `max_width`, `max_height`, `aspect_ratio` |
| Flex | `flex_grow`, `flex_shrink`, `flex_basis` |
| Spacing | `padding_px`, `padding_hv_px`, `padding_horizontal_px`, `padding_vertical_px`, `margin_px`, `gap_px` |
| Alignment | `items_start`, `items_center`, `items_end`, `items_stretch`, `justify_start`, `justify_center`, `justify_end`, `justify_between`, `justify_around`, `justify_evenly`, `align_self` |
| Position | `absolute()`, `relative()`, `inset` |

`width_percent(100.0)` and `width(Dimension::percent(1.0))` mean the same. `Dimension` and the other taffy types are re-exported from `vibe_ui::layout`.

Layout does not ask a widget how large its content is: `Widget::measure` exists but is never called. A widget without children gets only the size that its own style and its parent's flex rules give it. A `Button` with no width has a width of zero. A `Text` with no size still draws its text, but takes up no room. Give leaf widgets an explicit size, as the editor does.

`SplitPanel`, `TabControl` and `DockContainer` place their content themselves. Create the content with `add_widget` and pass its handle to the container.

## A frame

The host owns the GPU objects. Create them once:

```rust,ignore
use vibe_ui::render::{TextRenderer, UiPipeline};

let ui_pipeline = UiPipeline::new(&device, surface_format);
let text_renderer = TextRenderer::new(&device, &queue, surface_format);
```

Then, every frame:

```rust,ignore
use vibe_ui::widget::Size;

// Layout and events use logical pixels: physical pixels divided by the window's scale factor.
ui.layout(Size::new(logical_width, logical_height));
ui.draw();

ui_pipeline.set_screen_size(logical_width, logical_height);
ui_pipeline.set_physical_size(physical_width, physical_height);
ui_pipeline.prepare(&device, &queue, ui.draw_list());

text_renderer.set_screen_size(physical_width, physical_height);
text_renderer.set_scale_factor(scale_factor);
text_renderer.prepare(&device, &queue, ui.draw_list());

// Inside a render pass that targets the surface, with no depth attachment:
ui_pipeline.render(&mut render_pass);
text_renderer.render(&mut render_pass).expect("text rendering failed");

// After the frame:
text_renderer.trim();
```

All rectangles are drawn first and all text second. To draw something above the text of the main tree, such as an open menu, fill a second `DrawList`, submit the first pass, then call `prepare` and `render` again in a second pass. The old editor did this for menus and dialogs.

## Input

The host converts window events to `UiEvent` and passes them to `handle_event`. Positions are in logical pixels.

Continuing with the tree above, after `layout` has run:

```rust,ignore
let position = Vec2::new(40.0, 17.0);
ui.handle_event(&UiEvent::MouseMove { position });
ui.handle_event(&UiEvent::MouseButton {
    button: MouseButton::Left,
    state: ButtonState::Pressed,
    position,
    modifiers: Modifiers::default(),
});
ui.handle_event(&UiEvent::MouseButton {
    button: MouseButton::Left,
    state: ButtonState::Released,
    position,
    modifiers: Modifiers::default(),
});

if let Some(button) = ui.get_mut::<Button>(play) {
    if button.was_clicked() {
        println!("Play");
    }
}
```

Each event goes to exactly one widget:

| Event | Receiver |
|---|---|
| `MouseMove` | The focused widget while a mouse button is down, otherwise the widget under the cursor. Widgets also get `HoverEnter` and `HoverLeave` |
| `MouseButton`, pressed | The widget under the cursor. It becomes the focused widget first; the old and new one get `FocusLost` and `FocusGained` |
| `MouseButton`, released | The focused widget |
| `MouseWheel` | The widget under the cursor |
| `KeyDown`, `KeyUp`, `CharInput` | The focused widget |
| `TouchStart`, `TouchMove`, `TouchEnd` | Nobody |

"The widget under the cursor" is the deepest visible widget whose rectangle contains the point. If it ignores the event, no parent receives it: events do not bubble. `handle_event` returns that one widget's `EventResponse`.

Widgets report results through methods that the host polls after delivering events:

| Widget | Poll with |
|---|---|
| `Button` | `was_clicked()` |
| `TextBox` | `was_modified()`, `was_submitted()`, `text()` |
| `Dropdown` | `take_changed()`, `selected()` |
| `Tree`, `PropertyGrid`, `MenuBar` | `take_events()` |
| `TabControl` | `take_tab_changed_event()`, `take_tab_closed_event()` |
| `Dialog` | `take_result()` |

`UiContext::cursor()` returns a `CursorIcon`. The host applies it to the window.

## Widgets

All are in `vibe_ui::widgets`. The prelude exports the ones marked with *.

| Widget | What it does | Limits |
|---|---|---|
| `Container` * | Invisible box for layout | |
| `Panel` * | Box with `background`, `border_color`, `border_width` (default `1.0`) and `corner_radius` (default `4.0`) | |
| `Text` * | One line of text with optional `color` and `font_size` | |
| `Button` * | Label, hover and pressed states, optional `background` and `text_color` | The label is centred using an estimated text width |
| `TextBox` * | Single-line input with cursor, selection, placeholder | See below |
| `Tree` * | Expandable rows built from `TreeNode`, single or multiple selection | Does not scroll |
| `PropertyGrid` * | Sections of named `PropertyValue` rows (`Bool`, `Float`, `Vec3`, `String`, `Color`) | Only `Bool` rows can be edited, by clicking the checkbox. Does not scroll |
| `SplitPanel` * | Two panes with a draggable splitter. `SplitPanel::horizontal()` or `vertical()`, then `with_first`, `with_second`, `with_ratio` | |
| `TabControl` * | Tab bar with closable tabs. The content of the active tab fills the area below | Inactive content is not hidden. It gets an empty rectangle at the top-left corner of the window, and children with a fixed size are still drawn there |
| `DockContainer` * | Lays out panels from a `DockLayout` tree of splits, stacks and leaves. Splitters can be dragged | See below |
| `ScrollView` * | Draws scrollbars and tracks a scroll offset | Does not move or clip its children. See below |
| `MenuBar`, `Menu`, `MenuItem` | Menu bar with dropdown menus, submenus, separators, check marks and shortcut labels | The host must draw the open menu with `draw_overlay` and forward events to it |
| `Dialog`, `DialogManager` | Modal window with title, buttons and a `DialogResult` | Draws nothing in the tree. The host must call `draw_overlay` and route events through `DialogManager::handle_event` |
| `Dropdown` | Button that opens a list of options | The open list is outside the widget's rectangle, so clicks on the options do not reach it. Arrow keys and Enter work |
| `DockPanel` | Five fixed zones: left, right, top, bottom, centre | Was not used by the editor |

### TextBox

`TextBox` handles `CharInput`, Backspace, Delete, Left, Right, Home, End, Shift for selection, Ctrl+A, Enter (sets `was_submitted`) and Escape. Call `update(delta_seconds)` every frame to make the cursor blink.

- `cursor_position`, `set_cursor_position` and `selection` use byte offsets into the UTF-8 text, not character counts. Setting an offset inside a multi-byte character causes a panic on the next edit.
- A `KeyDown` for a letter, digit or space also inserts a character, assuming a US keyboard. A host that sends both `KeyDown` and `CharInput` for the same key press gets the character twice.
- A mouse click places the cursor using an estimated character width, so it is only correct for some fonts.
- Long text is not scrolled or clipped.

### DockContainer

```rust,no_run
use vibe_ui::prelude::*;

let mut ui = UiContext::new();
let root = ui.add_widget(Container::new());

let hierarchy = ui.add_widget(Panel::new());
let viewport = ui.add_widget(Container::new());
let console = ui.add_widget(Panel::new());

let layout = DockLayout {
    root: DockNode::horizontal_split(
        DockNode::leaf("hierarchy"),
        DockNode::vertical_split(DockNode::leaf("viewport"), DockNode::leaf("console"), 0.7),
        0.25,
    ),
    floating: vec![],
};

let mut dock = DockContainer::new()
    .with_dock_layout(layout)
    .with_layout_style(LayoutStyle::new().flex().flex_grow(1.0).width_percent(100.0));
dock.set_panel_widget("hierarchy", hierarchy);
dock.set_panel_widget("viewport", viewport);
dock.set_panel_widget("console", console);
ui.add_child(root, dock);
```

The tree is fixed apart from the split ratios. Panels cannot be dragged to another place, and `DockLayout::floating` is ignored. A `Stack` node draws a tab bar, but clicking a tab does nothing and every panel of the stack is drawn in the same rectangle. To change the arrangement, build a new `DockLayout` and call `set_dock_layout`.

### ScrollView

`ScrollView` handles the mouse wheel and scrollbar dragging and exposes the result as `scroll_offset()`. It does not apply that offset to its children and does not clip them. The wheel only reaches it where no child covers it, because events do not bubble. Content size is not measured; set it with `set_content_size`.

## Drawing

Widgets draw through a `DrawContext`, which appends to the `DrawList`:

| Method | Draws |
|---|---|
| `rect(rect, color)` | Filled rectangle |
| `rounded_rect(rect, color, radius)` | Filled rectangle with round corners |
| `rect_outline(rect, color, thickness)` | Outline |
| `rounded_rect_outline(rect, color, thickness, radius)` | Outline with round corners |
| `text(text, position, font_size, color)` | Text with its top-left corner at `position` |
| `push_clip(rect)`, `pop_clip()` | Limit drawing to a rectangle |
| `image(texture, rect, tint)` | Nothing. Image commands are skipped by the renderer |

Text uses the system UI font: `.AppleSystemUIFont` on macOS, `Segoe UI` on Windows, the default sans-serif elsewhere. `Theme::font_family` is not used.

## Theme

`Theme::dark()` is the default and `Theme::light()` is the alternative. A theme is a plain struct with public fields:

| Group | Fields |
|---|---|
| Backgrounds | `background`, `background_secondary`, `background_hover`, `background_active` |
| Text | `foreground`, `foreground_secondary`, `foreground_disabled` |
| Buttons | `accent`, `accent_hover`, `accent_active` |
| Status | `success`, `warning`, `error` |
| Borders | `border`, `border_focus`, `border_width`, `border_radius`, `border_radius_small`, `border_radius_large` |
| Font sizes | `font_size` (`13.0` in the dark theme), `font_size_small`, `font_size_large`, `font_size_heading` |
| Spacing | `spacing_xs`, `spacing_sm`, `spacing_md`, `spacing_lg`, `spacing_xl` |

Colours are `vibe_ui::theme::Color`, with `Color::rgb`, `Color::new`, `Color::from_rgb8` and `Color::from_hex("#252526")`, which returns an `Option`.

## Writing a widget

```rust,no_run
use vibe_ui::draw::DrawContext;
use vibe_ui::impl_widget_base;
use vibe_ui::prelude::*;
use vibe_ui::theme::Color;

pub struct Swatch {
    base: WidgetBase,
    color: Color,
}

impl Swatch {
    pub fn new(color: Color) -> Self {
        let mut base = WidgetBase::new("Swatch");
        base.layout = LayoutStyle::new().width_px(24.0).height_px(24.0);
        Self { base, color }
    }
}

impl Widget for Swatch {
    impl_widget_base!(Swatch);

    fn draw(&self, ctx: &mut DrawContext) {
        let radius = ctx.theme.border_radius;
        ctx.rounded_rect(self.base.rect, self.color, radius);
    }
}
```

`impl_widget_base!` expects a field named `base`. Override `handle_event` to react to input; the `EventContext` tells the widget whether it is focused or hovered and gives the drag distance. Override `cursor_icon` to request a cursor, and `child_bounds` to position children without taffy.

## Not working yet

Events and focus:

- Events do not bubble. A parent never sees an event that a child ignored.
- There is no keyboard focus traversal. Tab does not move focus, and `WidgetBase::focusable` is not read: a click focuses whatever widget is under the cursor.
- Touch events are dropped.
- There is no clipboard, no IME composition and no accessibility support.

Layout:

- `Widget::measure` is never called, so widgets are not sized to their content.
- `remove_widget` leaves the children of the removed widget in the context.

Rendering:

- Clip rectangles for shapes are not multiplied by the scale factor, so they are wrong on HiDPI displays. Text clipping is scaled correctly.
- Nested clips are broken for shapes: `pop_clip` removes all clipping instead of restoring the outer rectangle.
- All text is drawn over all shapes, whatever the widget order. There is no overlay layer; the host has to render a second draw list.
- Images are not drawn.
- The vertex buffer holds 65,536 vertices, which is 16,384 rectangles per `prepare` call. It does not grow, and the limit is not checked.
- Every text command is shaped again on every frame.
- `Theme::font_family` and `Theme::animation_duration` are not used. There are no animations.

Widgets:

- `ScrollView` does not scroll or clip its children.
- `Tree` and `PropertyGrid` do not scroll.
- `PropertyGrid` cannot edit numbers, vectors, strings or colours.
- `TextBox` uses byte offsets, cannot scroll, and can insert characters twice.
- `Dropdown` cannot be operated with the mouse through `UiContext`.
- `DockContainer` has no drag-and-drop docking, no floating panels and no working tab stacks.
- `TabControl` does not hide the content of inactive tabs.
- `list_view.rs` and `popup.rs` are in the source tree but are not compiled, so there is no list view or popup widget.
- There is no checkbox, slider, number input or colour picker.
