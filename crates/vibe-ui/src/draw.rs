//! Draw list and rendering commands.

use glam::Vec2;

use crate::theme::Color;
use crate::widget::Rect;

/// A handle to a texture resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureHandle(pub u64);

impl TextureHandle {
    /// An invalid/null texture handle.
    pub const NONE: Self = Self(0);
}

/// A rendering command.
#[derive(Debug, Clone)]
pub enum DrawCommand {
    /// Draw a filled rectangle.
    Rect {
        rect: Rect,
        color: Color,
        corner_radius: f32,
    },

    /// Draw a rectangle outline.
    RectOutline {
        rect: Rect,
        color: Color,
        thickness: f32,
        corner_radius: f32,
    },

    /// Draw text.
    Text {
        text: String,
        position: Vec2,
        font_size: f32,
        color: Color,
    },

    /// Draw an image/texture.
    Image {
        texture: TextureHandle,
        rect: Rect,
        uv: Rect,
        tint: Color,
    },

    /// Push a clip rectangle (scissor test).
    PushClip(Rect),

    /// Pop the clip rectangle.
    PopClip,
}

/// A list of draw commands to be rendered.
#[derive(Debug, Default)]
pub struct DrawList {
    /// The draw commands.
    pub commands: Vec<DrawCommand>,
    /// Current clip rectangle stack.
    clip_stack: Vec<Rect>,
}

impl DrawList {
    /// Creates a new empty draw list.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all commands.
    pub fn clear(&mut self) {
        self.commands.clear();
        self.clip_stack.clear();
    }

    /// Adds a draw command.
    pub fn push(&mut self, command: DrawCommand) {
        self.commands.push(command);
    }

    /// Draws a filled rectangle.
    pub fn rect(&mut self, rect: Rect, color: Color) {
        self.commands.push(DrawCommand::Rect {
            rect,
            color,
            corner_radius: 0.0,
        });
    }

    /// Draws a filled rectangle with rounded corners.
    pub fn rounded_rect(&mut self, rect: Rect, color: Color, corner_radius: f32) {
        self.commands.push(DrawCommand::Rect {
            rect,
            color,
            corner_radius,
        });
    }

    /// Draws a rectangle outline.
    pub fn rect_outline(&mut self, rect: Rect, color: Color, thickness: f32) {
        self.commands.push(DrawCommand::RectOutline {
            rect,
            color,
            thickness,
            corner_radius: 0.0,
        });
    }

    /// Draws a rounded rectangle outline.
    pub fn rounded_rect_outline(
        &mut self,
        rect: Rect,
        color: Color,
        thickness: f32,
        corner_radius: f32,
    ) {
        self.commands.push(DrawCommand::RectOutline {
            rect,
            color,
            thickness,
            corner_radius,
        });
    }

    /// Draws text at a position.
    pub fn text(&mut self, text: impl Into<String>, position: Vec2, font_size: f32, color: Color) {
        self.commands.push(DrawCommand::Text {
            text: text.into(),
            position,
            font_size,
            color,
        });
    }

    /// Draws an image.
    pub fn image(&mut self, texture: TextureHandle, rect: Rect, tint: Color) {
        self.commands.push(DrawCommand::Image {
            texture,
            rect,
            uv: Rect::UNIT,
            tint,
        });
    }

    /// Draws an image with custom UV coordinates.
    pub fn image_uv(&mut self, texture: TextureHandle, rect: Rect, uv: Rect, tint: Color) {
        self.commands.push(DrawCommand::Image {
            texture,
            rect,
            uv,
            tint,
        });
    }

    /// Pushes a clip rectangle.
    pub fn push_clip(&mut self, rect: Rect) {
        // Intersect with current clip if any
        let clipped = if let Some(current) = self.clip_stack.last() {
            current.intersection(&rect).unwrap_or(Rect::ZERO)
        } else {
            rect
        };

        self.clip_stack.push(clipped);
        self.commands.push(DrawCommand::PushClip(clipped));
    }

    /// Pops the current clip rectangle.
    pub fn pop_clip(&mut self) {
        self.clip_stack.pop();
        self.commands.push(DrawCommand::PopClip);
    }

    /// Returns the current clip rectangle, if any.
    #[must_use]
    pub fn current_clip(&self) -> Option<Rect> {
        self.clip_stack.last().copied()
    }

    /// Returns the number of commands.
    #[must_use]
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// Returns `true` if there are no commands.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }
}

/// Context passed to widgets during rendering.
pub struct DrawContext<'a> {
    /// The draw list to append commands to.
    pub draw_list: &'a mut DrawList,
    /// The theme for styling.
    pub theme: &'a crate::theme::Theme,
}

impl<'a> DrawContext<'a> {
    /// Creates a new draw context.
    pub fn new(draw_list: &'a mut DrawList, theme: &'a crate::theme::Theme) -> Self {
        Self { draw_list, theme }
    }

    /// Draws a filled rectangle.
    pub fn rect(&mut self, rect: Rect, color: Color) {
        self.draw_list.rect(rect, color);
    }

    /// Draws a filled rectangle with rounded corners.
    pub fn rounded_rect(&mut self, rect: Rect, color: Color, corner_radius: f32) {
        self.draw_list.rounded_rect(rect, color, corner_radius);
    }

    /// Draws a rectangle outline.
    pub fn rect_outline(&mut self, rect: Rect, color: Color, thickness: f32) {
        self.draw_list.rect_outline(rect, color, thickness);
    }

    /// Draws a rounded rectangle outline.
    pub fn rounded_rect_outline(
        &mut self,
        rect: Rect,
        color: Color,
        thickness: f32,
        corner_radius: f32,
    ) {
        self.draw_list
            .rounded_rect_outline(rect, color, thickness, corner_radius);
    }

    /// Draws text at a position.
    pub fn text(&mut self, text: impl Into<String>, position: Vec2, font_size: f32, color: Color) {
        self.draw_list.text(text, position, font_size, color);
    }

    /// Draws an image.
    pub fn image(&mut self, texture: TextureHandle, rect: Rect, tint: Color) {
        self.draw_list.image(texture, rect, tint);
    }

    /// Pushes a clip rectangle.
    pub fn push_clip(&mut self, rect: Rect) {
        self.draw_list.push_clip(rect);
    }

    /// Pops the current clip rectangle.
    pub fn pop_clip(&mut self) {
        self.draw_list.pop_clip();
    }
}
