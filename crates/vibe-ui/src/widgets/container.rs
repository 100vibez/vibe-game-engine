//! Container widget - a basic layout container.

use crate::draw::DrawContext;
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::widget::{Widget, WidgetBase};

/// A basic container widget for layout purposes.
///
/// Containers are invisible but participate in layout,
/// organizing their children according to flexbox rules.
pub struct Container {
    base: WidgetBase,
}

impl Container {
    /// Creates a new container.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("Container"),
        }
    }

    /// Sets the layout style.
    #[must_use]
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Sets the name for debugging.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.base.name = name.into();
        self
    }
}

impl Default for Container {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Container {
    impl_widget_base!(Container);

    fn draw(&self, _ctx: &mut DrawContext) {
        // Containers are invisible - they just provide layout
    }
}
