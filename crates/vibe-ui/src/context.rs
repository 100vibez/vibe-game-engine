//! Main UI context and widget management.

use std::collections::HashMap;

use glam::Vec2;
use taffy::{AvailableSpace, TaffyTree};

use crate::draw::{DrawContext, DrawList};
use crate::event::{EventResponse, UiEvent};
use crate::handle::WidgetHandle;
use crate::theme::Theme;
use crate::widget::{ArrangeContext, EventContext, Rect, Size, Widget};

/// The main UI context that manages all widgets.
pub struct UiContext {
    /// All widgets stored by handle.
    widgets: HashMap<WidgetHandle, Box<dyn Widget>>,

    /// Root widget handle.
    root: WidgetHandle,

    /// Currently focused widget.
    focus: Option<WidgetHandle>,

    /// Widget under mouse cursor.
    hover: Option<WidgetHandle>,

    /// Current mouse position.
    mouse_position: Vec2,

    /// Is mouse button currently down.
    mouse_down: bool,

    /// Position where drag started.
    drag_start: Option<Vec2>,

    /// Layout engine.
    layout_engine: TaffyTree<WidgetHandle>,

    /// Mapping from widget handle to taffy node.
    taffy_nodes: HashMap<WidgetHandle, taffy::NodeId>,

    /// The draw list for rendering.
    draw_list: DrawList,

    /// Current theme.
    theme: Theme,

    /// Size of the UI area.
    size: Size,
}

impl UiContext {
    /// Creates a new UI context.
    pub fn new() -> Self {
        Self {
            widgets: HashMap::new(),
            root: WidgetHandle::NONE,
            focus: None,
            hover: None,
            mouse_position: Vec2::ZERO,
            mouse_down: false,
            drag_start: None,
            layout_engine: TaffyTree::new(),
            taffy_nodes: HashMap::new(),
            draw_list: DrawList::new(),
            theme: Theme::default(),
            size: Size::new(800.0, 600.0),
        }
    }

    /// Creates a new UI context with a custom theme.
    pub fn with_theme(theme: Theme) -> Self {
        let mut ctx = Self::new();
        ctx.theme = theme;
        ctx
    }

    /// Sets the theme.
    pub fn set_theme(&mut self, theme: Theme) {
        self.theme = theme;
    }

    /// Returns a reference to the current theme.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Adds a widget to the UI.
    ///
    /// Returns the widget's handle.
    pub fn add_widget<W: Widget>(&mut self, widget: W) -> WidgetHandle {
        let handle = widget.handle();

        // Create taffy node
        let taffy_node = self
            .layout_engine
            .new_leaf_with_context(widget.base().layout.style.clone(), handle)
            .unwrap();

        self.taffy_nodes.insert(handle, taffy_node);
        self.widgets.insert(handle, Box::new(widget));

        // Set as root if no root exists
        if self.root.is_none() {
            self.root = handle;
        }

        handle
    }

    /// Adds a widget as a child of another widget.
    pub fn add_child<W: Widget>(&mut self, parent: WidgetHandle, widget: W) -> WidgetHandle {
        let handle = self.add_widget(widget);
        self.set_parent(handle, parent);
        handle
    }

    /// Sets the parent of a widget.
    pub fn set_parent(&mut self, child: WidgetHandle, parent: WidgetHandle) {
        // Update widget's parent reference
        if let Some(widget) = self.widgets.get_mut(&child) {
            widget.base_mut().parent = Some(parent);
        }

        // Update parent's children list
        if let Some(parent_widget) = self.widgets.get_mut(&parent) {
            if !parent_widget.base().children.contains(&child) {
                parent_widget.base_mut().children.push(child);
            }
        }

        // Update taffy tree
        if let (Some(&child_node), Some(&parent_node)) =
            (self.taffy_nodes.get(&child), self.taffy_nodes.get(&parent))
        {
            let _ = self.layout_engine.add_child(parent_node, child_node);
        }
    }

    /// Removes a widget from the UI.
    pub fn remove_widget(&mut self, handle: WidgetHandle) {
        // Remove from taffy
        if let Some(node) = self.taffy_nodes.remove(&handle) {
            let _ = self.layout_engine.remove(node);
        }

        // Remove from parent's children
        if let Some(widget) = self.widgets.get(&handle) {
            if let Some(parent_handle) = widget.base().parent {
                if let Some(parent) = self.widgets.get_mut(&parent_handle) {
                    parent.base_mut().children.retain(|&h| h != handle);
                }
            }
        }

        // Clear focus/hover if needed
        if self.focus == Some(handle) {
            self.focus = None;
        }
        if self.hover == Some(handle) {
            self.hover = None;
        }

        // Remove widget
        self.widgets.remove(&handle);
    }

    /// Sets the root widget.
    pub fn set_root(&mut self, handle: WidgetHandle) {
        self.root = handle;
    }

    /// Returns the root widget handle.
    pub fn root(&self) -> WidgetHandle {
        self.root
    }

    /// Gets a reference to a widget.
    pub fn get<W: Widget>(&self, handle: WidgetHandle) -> Option<&W> {
        self.widgets
            .get(&handle)
            .and_then(|w| w.as_any().downcast_ref::<W>())
    }

    /// Gets a mutable reference to a widget.
    pub fn get_mut<W: Widget>(&mut self, handle: WidgetHandle) -> Option<&mut W> {
        self.widgets
            .get_mut(&handle)
            .and_then(|w| w.as_any_mut().downcast_mut::<W>())
    }

    /// Gets a reference to a widget as a trait object.
    pub fn widget(&self, handle: WidgetHandle) -> Option<&dyn Widget> {
        self.widgets.get(&handle).map(|w| w.as_ref())
    }

    /// Gets a mutable reference to a widget as a trait object.
    pub fn widget_mut(&mut self, handle: WidgetHandle) -> Option<&mut dyn Widget> {
        self.widgets.get_mut(&handle).map(|w| w.as_mut())
    }

    /// Sets the focus to a specific widget.
    pub fn set_focus(&mut self, handle: Option<WidgetHandle>) {
        if self.focus != handle {
            // Send focus lost event to old focus
            if let Some(old_focus) = self.focus {
                self.send_event(old_focus, &UiEvent::FocusLost);
            }

            self.focus = handle;

            // Send focus gained event to new focus
            if let Some(new_focus) = self.focus {
                self.send_event(new_focus, &UiEvent::FocusGained);
            }
        }
    }

    /// Returns the currently focused widget.
    pub fn focus(&self) -> Option<WidgetHandle> {
        self.focus
    }

    /// Computes layout for all widgets.
    pub fn layout(&mut self, size: Size) {
        self.size = size;

        if self.root.is_none() {
            return;
        }

        // Sync taffy styles from widgets
        for (handle, widget) in &self.widgets {
            if let Some(&node) = self.taffy_nodes.get(handle) {
                let _ = self
                    .layout_engine
                    .set_style(node, widget.base().layout.style.clone());
            }
        }

        // Compute layout
        if let Some(&root_node) = self.taffy_nodes.get(&self.root) {
            let _ = self.layout_engine.compute_layout(
                root_node,
                taffy::Size {
                    width: AvailableSpace::Definite(size.width),
                    height: AvailableSpace::Definite(size.height),
                },
            );

            // Apply computed layout to widgets
            self.apply_layout(self.root, 0.0, 0.0);
        }
    }

    /// Recursively applies computed layout to widgets.
    fn apply_layout(&mut self, handle: WidgetHandle, offset_x: f32, offset_y: f32) {
        let layout = if let Some(&node) = self.taffy_nodes.get(&handle) {
            self.layout_engine.layout(node).ok().copied()
        } else {
            None
        };

        if let Some(layout) = layout {
            let rect = Rect::new(
                offset_x + layout.location.x,
                offset_y + layout.location.y,
                layout.size.width,
                layout.size.height,
            );

            // Get children before borrowing widget mutably
            let children: Vec<WidgetHandle> = self
                .widgets
                .get(&handle)
                .map(|w| w.base().children.clone())
                .unwrap_or_default();

            // Apply to widget
            if let Some(widget) = self.widgets.get_mut(&handle) {
                let ctx = ArrangeContext { theme: &self.theme };
                widget.arrange(&ctx, rect);
            }

            // Apply to children
            for child in children {
                self.apply_layout(child, rect.x, rect.y);
            }
        }
    }

    /// Handles an input event.
    pub fn handle_event(&mut self, event: &UiEvent) -> EventResponse {
        match event {
            UiEvent::MouseMove { position } => {
                self.mouse_position = *position;

                // Update hover
                let new_hover = self.hit_test(*position);
                if new_hover != self.hover {
                    self.hover = new_hover;
                }

                // Send to focused widget if dragging
                if self.mouse_down {
                    if let Some(focus) = self.focus {
                        return self.send_event(focus, event);
                    }
                }

                // Send to hovered widget
                if let Some(hover) = self.hover {
                    return self.send_event(hover, event);
                }
            }

            UiEvent::MouseButton {
                button: _,
                state,
                position,
                modifiers: _,
            } => {
                self.mouse_position = *position;

                match state {
                    crate::event::ButtonState::Pressed => {
                        self.mouse_down = true;
                        self.drag_start = Some(*position);

                        // Update focus to clicked widget
                        let clicked = self.hit_test(*position);
                        self.set_focus(clicked);

                        if let Some(handle) = clicked {
                            return self.send_event(handle, event);
                        }
                    }
                    crate::event::ButtonState::Released => {
                        self.mouse_down = false;
                        self.drag_start = None;

                        if let Some(focus) = self.focus {
                            return self.send_event(focus, event);
                        }
                    }
                }
            }

            UiEvent::MouseWheel { position, .. } => {
                self.mouse_position = *position;

                // Send to hovered widget
                if let Some(hover) = self.hit_test(*position) {
                    return self.send_event(hover, event);
                }
            }

            UiEvent::KeyDown { .. } | UiEvent::KeyUp { .. } | UiEvent::CharInput { .. } => {
                // Send to focused widget
                if let Some(focus) = self.focus {
                    return self.send_event(focus, event);
                }
            }

            _ => {}
        }

        EventResponse::Ignored
    }

    /// Sends an event to a specific widget.
    fn send_event(&mut self, handle: WidgetHandle, event: &UiEvent) -> EventResponse {
        // Create event context
        let ctx_data = EventContextData {
            target: handle,
            focus: self.focus,
            hover: self.hover,
            dragging: self.mouse_down,
            drag_start: self.drag_start,
            mouse_position: self.mouse_position,
        };

        // Send event to widget
        if let Some(widget) = self.widgets.get_mut(&handle) {
            let mut ctx = EventContext {
                target: ctx_data.target,
                focus: ctx_data.focus,
                hover: ctx_data.hover,
                dragging: ctx_data.dragging,
                drag_start: ctx_data.drag_start,
                mouse_position: ctx_data.mouse_position,
                theme: &self.theme,
            };
            widget.handle_event(&mut ctx, event)
        } else {
            EventResponse::Ignored
        }
    }

    /// Performs hit testing to find the widget at a position.
    pub fn hit_test(&self, position: Vec2) -> Option<WidgetHandle> {
        if self.root.is_none() {
            return None;
        }
        self.hit_test_recursive(self.root, position)
    }

    fn hit_test_recursive(&self, handle: WidgetHandle, position: Vec2) -> Option<WidgetHandle> {
        let widget = self.widgets.get(&handle)?;
        let base = widget.base();

        // Skip invisible widgets
        if !base.visible || !base.rect.contains(position) {
            return None;
        }

        // Check children in reverse order (topmost first)
        for &child in base.children.iter().rev() {
            if let Some(hit) = self.hit_test_recursive(child, position) {
                return Some(hit);
            }
        }

        Some(handle)
    }

    /// Renders all widgets to the draw list.
    pub fn draw(&mut self) {
        self.draw_list.clear();

        if !self.root.is_none() {
            self.draw_recursive(self.root);
        }
    }

    fn draw_recursive(&mut self, handle: WidgetHandle) {
        // Get widget data we need
        let (visible, children, _rect) = {
            if let Some(widget) = self.widgets.get(&handle) {
                let base = widget.base();
                (base.visible, base.children.clone(), base.rect)
            } else {
                return;
            }
        };

        if !visible {
            return;
        }

        // Draw widget
        // We need to temporarily take the widget out to avoid borrow issues
        if let Some(widget) = self.widgets.remove(&handle) {
            {
                let mut ctx = DrawContext::new(&mut self.draw_list, &self.theme);
                widget.draw(&mut ctx);
            }
            self.widgets.insert(handle, widget);
        }

        // Draw children
        for child in children {
            self.draw_recursive(child);
        }
    }

    /// Returns a reference to the draw list.
    pub fn draw_list(&self) -> &DrawList {
        &self.draw_list
    }

    /// Returns a mutable reference to the draw list.
    ///
    /// This can be used to add overlay draw commands after the main UI
    /// has been drawn, such as drag-and-drop previews.
    pub fn draw_list_mut(&mut self) -> &mut DrawList {
        &mut self.draw_list
    }

    /// Returns the current UI size.
    pub fn size(&self) -> Size {
        self.size
    }
}

impl Default for UiContext {
    fn default() -> Self {
        Self::new()
    }
}

/// Helper struct for event context data.
struct EventContextData {
    target: WidgetHandle,
    focus: Option<WidgetHandle>,
    hover: Option<WidgetHandle>,
    dragging: bool,
    drag_start: Option<Vec2>,
    mouse_position: Vec2,
}
