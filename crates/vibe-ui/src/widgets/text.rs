//! Text widget - displays static text.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{MeasureContext, Size, Widget, WidgetBase};

/// A widget that displays static text.
pub struct Text {
    base: WidgetBase,
    /// The text content.
    pub text: String,
    /// Text color (None = use theme default).
    pub color: Option<Color>,
    /// Font size (None = use theme default).
    pub font_size: Option<f32>,
}

impl Text {
    /// Creates a new text widget.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            base: WidgetBase::new("Text"),
            text: text.into(),
            color: None,
            font_size: None,
        }
    }

    /// Sets the layout style.
    #[must_use]
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Sets the text color.
    #[must_use]
    pub fn with_color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    /// Sets the font size.
    #[must_use]
    pub fn with_font_size(mut self, size: f32) -> Self {
        self.font_size = Some(size);
        self
    }

    /// Sets the text content.
    pub fn set_text(&mut self, text: impl Into<String>) {
        self.text = text.into();
    }
}

impl Widget for Text {
    impl_widget_base!(Text);

    fn measure(&self, ctx: &MeasureContext) -> Size {
        // Rough estimate: ~8 pixels per character, height = font size
        let font_size = self.font_size.unwrap_or(ctx.theme.font_size);
        let char_width = font_size * 0.6;
        let width = self.text.len() as f32 * char_width;
        let height = font_size * 1.2;

        Size::new(width, height)
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let color = self.color.unwrap_or(ctx.theme.foreground);
        let font_size = self.font_size.unwrap_or(ctx.theme.font_size);

        // Vertically center text within rect
        let text_height = font_size;
        let y_offset = (rect.height - text_height) / 2.0;
        let position = Vec2::new(rect.x, rect.y + y_offset);

        ctx.text(&self.text, position, font_size, color);
    }
}
