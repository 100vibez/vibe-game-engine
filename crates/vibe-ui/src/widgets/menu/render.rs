//! Shared rendering utilities for menu widgets.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::theme::Color;
use crate::widget::Rect;

use super::item::MenuItem;
use super::layout::MenuMetrics;

/// Draws a multi-layer shadow effect for menus.
pub fn draw_menu_shadow(ctx: &mut DrawContext, rect: Rect, border_radius: f32) {
    // Outer shadow (softer, larger)
    let shadow_color_outer = Color::new(0.0, 0.0, 0.0, 0.3);
    let shadow_offset_outer = 4.0;
    let shadow_rect_outer = Rect::new(
        rect.x + shadow_offset_outer,
        rect.y + shadow_offset_outer,
        rect.width,
        rect.height,
    );
    ctx.rounded_rect(shadow_rect_outer, shadow_color_outer, border_radius + 2.0);

    // Inner shadow (sharper, closer)
    let shadow_color_inner = Color::new(0.0, 0.0, 0.0, 0.4);
    let shadow_offset_inner = 2.0;
    let shadow_rect_inner = Rect::new(
        rect.x + shadow_offset_inner,
        rect.y + shadow_offset_inner,
        rect.width,
        rect.height,
    );
    ctx.rounded_rect(shadow_rect_inner, shadow_color_inner, border_radius);
}

/// Colors used for rendering menu items.
pub struct MenuColors {
    pub background: Color,
    pub border: Color,
    pub text: Color,
    pub text_disabled: Color,
    pub text_secondary: Color,
    pub hover: Color,
}

impl MenuColors {
    /// Creates menu colors from theme with optional overrides.
    pub fn from_theme(
        theme: &crate::theme::Theme,
        background_override: Option<Color>,
        text_override: Option<Color>,
        disabled_override: Option<Color>,
        hover_override: Option<Color>,
    ) -> Self {
        Self {
            background: background_override.unwrap_or_else(|| {
                Color::from_hex("#3c3c3c").unwrap_or(theme.background_secondary)
            }),
            border: Color::from_hex("#505050").unwrap_or(theme.border),
            text: text_override.unwrap_or(theme.foreground),
            text_disabled: disabled_override.unwrap_or(theme.foreground_disabled),
            text_secondary: theme.foreground_secondary,
            hover: hover_override
                .unwrap_or_else(|| Color::from_hex("#094771").unwrap_or(theme.background_active)),
        }
    }
}

/// Draws the menu background with rounded corners and border.
pub fn draw_menu_background(ctx: &mut DrawContext, rect: Rect, colors: &MenuColors) {
    let theme = ctx.theme;

    // Background
    ctx.rounded_rect(rect, colors.background, theme.border_radius);

    // Highlight line at top
    let highlight_rect = Rect::new(rect.x + 1.0, rect.y, rect.width - 2.0, 1.0);
    let highlight_color = Color::new(1.0, 1.0, 1.0, 0.05);
    ctx.rect(highlight_rect, highlight_color);

    // Border
    ctx.rounded_rect_outline(rect, colors.border, theme.border_width, theme.border_radius);
}

/// Draws all menu items within a rect.
#[allow(clippy::too_many_arguments)]
pub fn draw_menu_items(
    ctx: &mut DrawContext,
    rect: Rect,
    items: &[MenuItem],
    metrics: &MenuMetrics,
    colors: &MenuColors,
    hovered_index: Option<usize>,
    draw_checkmarks: bool,
) {
    let theme = ctx.theme;
    let font_size = theme.font_size;
    let char_width = font_size * 0.6;

    let mut y_offset = 0.0;

    for (i, item) in items.iter().enumerate() {
        if item.is_separator() {
            // Draw separator line
            let sep_y = rect.y + y_offset + metrics.separator_height * 0.5;
            let sep_rect = Rect::new(rect.x + 4.0, sep_y, rect.width - 8.0, theme.border_width);
            ctx.rect(sep_rect, theme.border);
            y_offset += metrics.separator_height;
            continue;
        }

        // Inset hover rect slightly from edges
        let hover_inset = 3.0;
        let item_rect = Rect::new(
            rect.x + hover_inset,
            rect.y + y_offset,
            rect.width - hover_inset * 2.0,
            metrics.row_height,
        );

        // Hover background
        if hovered_index == Some(i) && item.enabled {
            ctx.rounded_rect(item_rect, colors.hover, theme.border_radius_small);
        }

        // Checkmark
        if draw_checkmarks && item.checked {
            let check_x = rect.x + 4.0;
            let check_y = rect.y + y_offset + (metrics.row_height - font_size) * 0.5;
            ctx.text(
                "\u{2713}",
                Vec2::new(check_x, check_y),
                font_size,
                colors.text,
            );
        }

        // Label
        if let Some(label) = item.label() {
            let label_x = rect.x + metrics.padding_h + 16.0;
            let label_y = rect.y + y_offset + (metrics.row_height - font_size) * 0.5;
            let color = if item.enabled {
                colors.text
            } else {
                colors.text_disabled
            };
            ctx.text(label, Vec2::new(label_x, label_y), font_size, color);
        }

        // Shortcut (right-aligned)
        if let Some(shortcut) = item.shortcut() {
            let shortcut_width = shortcut.len() as f32 * char_width;
            let shortcut_x = rect.x + rect.width - metrics.padding_h - shortcut_width - 16.0;
            let shortcut_y = rect.y + y_offset + (metrics.row_height - font_size) * 0.5;
            let color = if item.enabled {
                colors.text_secondary
            } else {
                colors.text_disabled
            };
            ctx.text(
                shortcut,
                Vec2::new(shortcut_x, shortcut_y),
                font_size,
                color,
            );
        }

        // Submenu arrow
        if item.is_submenu() {
            let arrow_x = rect.x + rect.width - metrics.padding_h - 8.0;
            let arrow_y = rect.y + y_offset + (metrics.row_height - font_size) * 0.5;
            let color = if item.enabled {
                colors.text
            } else {
                colors.text_disabled
            };
            ctx.text(
                "\u{25B6}",
                Vec2::new(arrow_x, arrow_y),
                font_size * 0.7,
                color,
            );
        }

        y_offset += metrics.row_height;
    }
}
