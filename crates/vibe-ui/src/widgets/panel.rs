//! Panel widget - a styled container with background.

use crate::draw::DrawContext;
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{Widget, WidgetBase};

/// A styled container with background color and optional border.
pub struct Panel {
    base: WidgetBase,
    /// Background color (None = use theme default).
    pub background: Option<Color>,
    /// Border color (None = no border).
    pub border_color: Option<Color>,
    /// Border width.
    pub border_width: f32,
    /// Corner radius.
    pub corner_radius: f32,
}

impl Panel {
    /// Creates a new panel.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("Panel"),
            background: None,
            border_color: None,
            border_width: 1.0,
            corner_radius: 4.0,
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

    /// Sets the background color.
    #[must_use]
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets the border color.
    #[must_use]
    pub fn with_border(mut self, color: Color) -> Self {
        self.border_color = Some(color);
        self
    }

    /// Sets the border width.
    #[must_use]
    pub fn with_border_width(mut self, width: f32) -> Self {
        self.border_width = width;
        self
    }

    /// Sets the corner radius.
    #[must_use]
    pub fn with_corner_radius(mut self, radius: f32) -> Self {
        self.corner_radius = radius;
        self
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Panel {
    impl_widget_base!(Panel);

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;

        // Draw background
        let bg_color = self.background.unwrap_or(ctx.theme.background_secondary);
        ctx.rounded_rect(rect, bg_color, self.corner_radius);

        // Draw border
        if let Some(border_color) = self.border_color {
            ctx.rounded_rect_outline(rect, border_color, self.border_width, self.corner_radius);
        }
    }
}
