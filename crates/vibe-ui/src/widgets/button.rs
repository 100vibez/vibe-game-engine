//! Button widget - an interactive clickable button.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, MouseButton, UiEvent};
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Size, Widget, WidgetBase};

/// An interactive button widget.
pub struct Button {
    base: WidgetBase,
    /// Button label text.
    pub label: String,
    /// Whether the button is currently hovered.
    hovered: bool,
    /// Whether the button is currently pressed.
    pressed: bool,
    /// Set to true when clicked (cleared after read).
    clicked: bool,
    /// Custom background color.
    pub background: Option<Color>,
    /// Custom text color.
    pub text_color: Option<Color>,
}

impl Button {
    /// Creates a new button with the given label.
    pub fn new(label: impl Into<String>) -> Self {
        let mut base = WidgetBase::new("Button");
        base.focusable = true;

        Self {
            base,
            label: label.into(),
            hovered: false,
            pressed: false,
            clicked: false,
            background: None,
            text_color: None,
        }
    }

    /// Sets the layout style.
    #[must_use]
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Sets a custom background color.
    #[must_use]
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets a custom text color.
    #[must_use]
    pub fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Returns `true` if the button was clicked since last check.
    ///
    /// This clears the clicked state.
    pub fn was_clicked(&mut self) -> bool {
        let clicked = self.clicked;
        self.clicked = false;
        clicked
    }

    /// Returns `true` if the button is currently hovered.
    #[must_use]
    pub fn is_hovered(&self) -> bool {
        self.hovered
    }

    /// Returns `true` if the button is currently pressed.
    #[must_use]
    pub fn is_pressed(&self) -> bool {
        self.pressed
    }

    /// Sets the button label.
    pub fn set_label(&mut self, label: impl Into<String>) {
        self.label = label.into();
    }
}

impl Widget for Button {
    impl_widget_base!(Button);

    fn measure(&self, ctx: &MeasureContext) -> Size {
        // Button size: text width + padding
        let font_size = ctx.theme.font_size;
        let char_width = font_size * 0.6;
        let text_width = self.label.len() as f32 * char_width;
        let padding = ctx.theme.spacing_md * 2.0;

        Size::new(text_width + padding * 2.0, font_size + padding)
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseMove { position } => {
                self.hovered = self.base.rect.contains(*position);
                EventResponse::Handled
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state,
                position,
                modifiers: _,
            } => {
                let inside = self.base.rect.contains(*position);

                match state {
                    ButtonState::Pressed if inside => {
                        self.pressed = true;
                        EventResponse::Handled
                    }
                    ButtonState::Released if self.pressed && inside => {
                        self.pressed = false;
                        self.clicked = true;
                        log::debug!("Button '{}' clicked", self.label);
                        EventResponse::Handled
                    }
                    ButtonState::Released => {
                        self.pressed = false;
                        EventResponse::Handled
                    }
                    ButtonState::Pressed => EventResponse::Ignored,
                }
            }

            UiEvent::FocusLost => {
                self.hovered = false;
                self.pressed = false;
                EventResponse::Handled
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let theme = ctx.theme;

        // Determine background color based on state
        let bg_color = if !self.base.enabled {
            theme.background_active
        } else if self.pressed {
            self.background
                .map_or(theme.accent_active, |c| c.lerp(Color::BLACK, 0.2))
        } else if self.hovered {
            self.background
                .map_or(theme.accent_hover, |c| c.lerp(Color::WHITE, 0.1))
        } else {
            self.background.unwrap_or(theme.accent)
        };

        // Draw background
        ctx.rounded_rect(rect, bg_color, theme.border_radius);

        // Draw text
        let text_color = if self.base.enabled {
            self.text_color.unwrap_or(Color::WHITE)
        } else {
            theme.foreground_disabled
        };

        // Center text in button
        let font_size = theme.font_size;
        let text_width = self.label.len() as f32 * font_size * 0.6;
        let text_x = rect.x + (rect.width - text_width) * 0.5;
        let text_y = rect.y + (rect.height - font_size) * 0.5;

        ctx.text(
            &self.label,
            Vec2::new(text_x, text_y),
            font_size,
            text_color,
        );
    }
}
