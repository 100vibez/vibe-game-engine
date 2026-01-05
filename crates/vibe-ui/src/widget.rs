//! Widget trait and base types.

use std::any::{Any, TypeId};

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{CursorIcon, EventResponse, UiEvent};
use crate::handle::WidgetHandle;
use crate::layout::LayoutStyle;

/// A rectangle in UI coordinates.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rect {
    /// Top-left X coordinate.
    pub x: f32,
    /// Top-left Y coordinate.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Rect {
    /// Creates a new rectangle.
    #[must_use]
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Creates a rectangle from position and size.
    #[must_use]
    pub fn from_pos_size(pos: Vec2, size: Vec2) -> Self {
        Self {
            x: pos.x,
            y: pos.y,
            width: size.x,
            height: size.y,
        }
    }

    /// Returns the top-left position.
    #[must_use]
    pub fn position(&self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }

    /// Returns the size.
    #[must_use]
    pub fn size(&self) -> Vec2 {
        Vec2::new(self.width, self.height)
    }

    /// Returns the center point.
    #[must_use]
    pub fn center(&self) -> Vec2 {
        Vec2::new(self.x + self.width * 0.5, self.y + self.height * 0.5)
    }

    /// Returns the bottom-right corner.
    #[must_use]
    pub fn max(&self) -> Vec2 {
        Vec2::new(self.x + self.width, self.y + self.height)
    }

    /// Returns `true` if the point is inside the rectangle.
    #[must_use]
    pub fn contains(&self, point: Vec2) -> bool {
        point.x >= self.x
            && point.x < self.x + self.width
            && point.y >= self.y
            && point.y < self.y + self.height
    }

    /// Returns the intersection of two rectangles, or `None` if they don't overlap.
    #[must_use]
    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let x1 = self.x.max(other.x);
        let y1 = self.y.max(other.y);
        let x2 = (self.x + self.width).min(other.x + other.width);
        let y2 = (self.y + self.height).min(other.y + other.height);

        if x2 > x1 && y2 > y1 {
            Some(Rect::new(x1, y1, x2 - x1, y2 - y1))
        } else {
            None
        }
    }

    /// A unit rectangle (0,0) to (1,1).
    pub const UNIT: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };

    /// A zero-sized rectangle.
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        width: 0.0,
        height: 0.0,
    };
}

/// Size constraint for layout.
#[derive(Debug, Clone, Copy, Default)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}

impl Size {
    #[must_use]
    pub fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    #[must_use]
    pub fn zero() -> Self {
        Self::new(0.0, 0.0)
    }
}

impl From<Vec2> for Size {
    fn from(v: Vec2) -> Self {
        Self::new(v.x, v.y)
    }
}

impl From<Size> for Vec2 {
    fn from(s: Size) -> Self {
        Vec2::new(s.width, s.height)
    }
}

/// Base data shared by all widgets.
pub struct WidgetBase {
    /// Unique handle for this widget instance.
    pub handle: WidgetHandle,

    /// Human-readable name (for debugging).
    pub name: String,

    /// Parent widget handle (None for root).
    pub parent: Option<WidgetHandle>,

    /// Child widget handles.
    pub children: Vec<WidgetHandle>,

    /// Layout style properties.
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

impl WidgetBase {
    /// Creates a new widget base with default values.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            handle: WidgetHandle::new(),
            name: name.into(),
            parent: None,
            children: Vec::new(),
            layout: LayoutStyle::default(),
            rect: Rect::ZERO,
            visible: true,
            focusable: false,
            enabled: true,
            user_data: None,
        }
    }

    /// Sets the widget name.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.name = name.into();
        self
    }

    /// Sets whether the widget is focusable.
    #[must_use]
    pub fn with_focusable(mut self, focusable: bool) -> Self {
        self.focusable = focusable;
        self
    }
}

impl Default for WidgetBase {
    fn default() -> Self {
        Self::new("")
    }
}

/// Context for measuring widget size.
pub struct MeasureContext<'a> {
    /// Available space for the widget.
    pub available: Size,
    /// Theme for style information.
    pub theme: &'a crate::theme::Theme,
}

/// Context for arranging widgets.
pub struct ArrangeContext<'a> {
    /// Theme for style information.
    pub theme: &'a crate::theme::Theme,
}

/// Context for handling events.
pub struct EventContext<'a> {
    /// The widget receiving the event.
    pub target: WidgetHandle,
    /// Currently focused widget.
    pub focus: Option<WidgetHandle>,
    /// Widget under the mouse cursor.
    pub hover: Option<WidgetHandle>,
    /// Whether a mouse drag is in progress.
    pub dragging: bool,
    /// Mouse position when drag started.
    pub drag_start: Option<Vec2>,
    /// Current mouse position.
    pub mouse_position: Vec2,
    /// Theme reference.
    pub theme: &'a crate::theme::Theme,
}

impl EventContext<'_> {
    /// Returns `true` if a drag operation is in progress.
    #[must_use]
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Returns the drag delta since the drag started.
    #[must_use]
    pub fn drag_delta(&self) -> Vec2 {
        self.drag_start
            .map_or(Vec2::ZERO, |start| self.mouse_position - start)
    }

    /// Returns `true` if this widget currently has focus.
    #[must_use]
    pub fn has_focus(&self) -> bool {
        self.focus == Some(self.target)
    }

    /// Returns `true` if the mouse is over this widget.
    #[must_use]
    pub fn is_hovered(&self) -> bool {
        self.hover == Some(self.target)
    }
}

/// The core trait that all UI widgets implement.
pub trait Widget: Send + Sync + 'static {
    /// Returns the Rust `TypeId` for downcasting.
    fn type_id(&self) -> TypeId {
        TypeId::of::<Self>()
    }

    /// Returns the widget's unique handle.
    fn handle(&self) -> WidgetHandle;

    /// Returns a reference to the base widget data.
    fn base(&self) -> &WidgetBase;

    /// Returns a mutable reference to the base widget data.
    fn base_mut(&mut self) -> &mut WidgetBase;

    /// Measures the widget's desired size given constraints.
    ///
    /// The default implementation returns zero size.
    fn measure(&self, _ctx: &MeasureContext) -> Size {
        Size::zero()
    }

    /// Arranges the widget within its allocated bounds.
    ///
    /// Called after layout is computed. The default implementation
    /// stores the bounds in the widget's rect.
    fn arrange(&mut self, _ctx: &ArrangeContext, bounds: Rect) {
        self.base_mut().rect = bounds;
    }

    /// Handles an input event.
    ///
    /// Return `EventResponse::Handled` to stop propagation.
    fn handle_event(&mut self, _ctx: &mut EventContext, _event: &UiEvent) -> EventResponse {
        EventResponse::Ignored
    }

    /// Renders the widget to the draw context.
    fn draw(&self, ctx: &mut DrawContext);

    /// Returns this widget as `Any` for downcasting.
    fn as_any(&self) -> &dyn Any;

    /// Returns this widget as mutable `Any` for downcasting.
    fn as_any_mut(&mut self) -> &mut dyn Any;

    /// Returns custom layout bounds for a child widget.
    ///
    /// Container widgets like `SplitPanel` that manage their own child layout
    /// can override this method to provide custom bounds for children.
    /// Returns `None` by default, meaning taffy computes the child's layout.
    fn child_bounds(&self, _child: WidgetHandle) -> Option<Rect> {
        None
    }

    /// Returns the cursor icon this widget wants when hovered.
    ///
    /// Widgets can override this to request specific cursors (e.g., resize cursors).
    /// Returns `CursorIcon::Default` by default.
    fn cursor_icon(&self) -> CursorIcon {
        CursorIcon::Default
    }
}

/// Helper macro for implementing common Widget trait methods.
#[macro_export]
macro_rules! impl_widget_base {
    ($ty:ty) => {
        fn handle(&self) -> $crate::handle::WidgetHandle {
            self.base.handle
        }

        fn base(&self) -> &$crate::widget::WidgetBase {
            &self.base
        }

        fn base_mut(&mut self) -> &mut $crate::widget::WidgetBase {
            &mut self.base
        }

        fn as_any(&self) -> &dyn std::any::Any {
            self
        }

        fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
            self
        }
    };
}
