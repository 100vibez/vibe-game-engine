//! Menu rendering utilities.
//!
//! This module provides helper functions for drawing menu elements:
//! - Shadow effects
//! - Background and borders
//! - Menu items (labels, shortcuts, arrows)
//! - Separators

use glam::Vec2;

use crate::draw::DrawContext;
use crate::theme::{Color, Theme};
use crate::widget::Rect;

use super::item::MenuItem;
use super::layout::{calculate_menu_height, calculate_menu_width, MenuLayoutConfig};

/// Styling options for rendering menus.
#[derive(Debug, Clone)]
pub struct MenuStyle {
    /// Custom background color.
    pub background: Option<Color>,
    /// Custom hover background color.
    pub hover_color: Option<Color>,
    /// Custom text color.
    pub text_color: Option<Color>,
    /// Custom disabled text color.
    pub disabled_color: Option<Color>,
    /// Height of each menu item row.
    pub row_height: f32,
    /// Height of separator items.
    pub separator_height: f32,
    /// Horizontal padding.
    pub padding_h: f32,
}

impl Default for MenuStyle {
    fn default() -> Self {
        Self {
            background: None,
            hover_color: None,
            text_color: None,
            disabled_color: None,
            row_height: 24.0,
            separator_height: 8.0,
            padding_h: 12.0,
        }
    }
}

/// Draws the shadow layers for a menu.
pub fn draw_menu_shadow(ctx: &mut DrawContext, rect: Rect) {
    let theme = ctx.theme;

    // Outer shadow (softer, larger)
    let shadow_color_outer = Color::new(0.0, 0.0, 0.0, 0.3);
    let shadow_offset_outer = 4.0;
    let shadow_rect_outer = Rect::new(
        rect.x + shadow_offset_outer,
        rect.y + shadow_offset_outer,
        rect.width,
        rect.height,
    );
    ctx.rounded_rect(
        shadow_rect_outer,
        shadow_color_outer,
        theme.border_radius + 2.0,
    );

    // Inner shadow (sharper, closer)
    let shadow_color_inner = Color::new(0.0, 0.0, 0.0, 0.4);
    let shadow_offset_inner = 2.0;
    let shadow_rect_inner = Rect::new(
        rect.x + shadow_offset_inner,
        rect.y + shadow_offset_inner,
        rect.width,
        rect.height,
    );
    ctx.rounded_rect(shadow_rect_inner, shadow_color_inner, theme.border_radius);
}

/// Draws the menu background, highlight, and border.
pub fn draw_menu_background(ctx: &mut DrawContext, rect: Rect, style: &MenuStyle) {
    let theme = ctx.theme;

    // Menu background
    let bg_color = style
        .background
        .unwrap_or_else(|| Color::from_hex("#3c3c3c").unwrap_or(theme.background_secondary));
    ctx.rounded_rect(rect, bg_color, theme.border_radius);

    // Highlight line at top
    let highlight_rect = Rect::new(rect.x + 1.0, rect.y, rect.width - 2.0, 1.0);
    let highlight_color = Color::new(1.0, 1.0, 1.0, 0.05);
    ctx.rect(highlight_rect, highlight_color);

    // Border
    let border_color = Color::from_hex("#505050").unwrap_or(theme.border);
    ctx.rounded_rect_outline(rect, border_color, theme.border_width, theme.border_radius);
}

/// Draws a submenu shadow (simpler than main menu).
pub fn draw_submenu_shadow(ctx: &mut DrawContext, rect: Rect) {
    let theme = ctx.theme;
    let shadow_color = Color::new(0.0, 0.0, 0.0, 0.4);
    let shadow_rect = Rect::new(rect.x + 3.0, rect.y + 3.0, rect.width, rect.height);
    ctx.rounded_rect(shadow_rect, shadow_color, theme.border_radius);
}

/// Gets the colors for rendering menu items.
#[must_use]
pub fn get_menu_colors(theme: &Theme, style: &MenuStyle) -> MenuColors {
    MenuColors {
        text: style.text_color.unwrap_or(theme.foreground),
        disabled: style.disabled_color.unwrap_or(theme.foreground_disabled),
        hover: style
            .hover_color
            .unwrap_or_else(|| Color::from_hex("#094771").unwrap_or(theme.background_active)),
        shortcut: theme.foreground_secondary,
    }
}

/// Colors used for rendering menu items.
pub struct MenuColors {
    /// Text color for enabled items.
    pub text: Color,
    /// Text color for disabled items.
    pub disabled: Color,
    /// Background color for hovered items.
    pub hover: Color,
    /// Color for shortcut text.
    pub shortcut: Color,
}

/// Draws a single menu item.
#[allow(clippy::too_many_arguments)]
pub fn draw_menu_item(
    ctx: &mut DrawContext,
    item: &MenuItem,
    rect: Rect,
    y_offset: f32,
    is_hovered: bool,
    style: &MenuStyle,
    colors: &MenuColors,
    char_width: f32,
) {
    let theme = ctx.theme;
    let font_size = theme.font_size;

    let hover_inset = 3.0;
    let item_rect = Rect::new(
        rect.x + hover_inset,
        rect.y + y_offset,
        rect.width - hover_inset * 2.0,
        style.row_height,
    );

    // Hover background
    if is_hovered && item.enabled {
        ctx.rounded_rect(item_rect, colors.hover, theme.border_radius_small);
    }

    // Checkmark
    if item.checked {
        let check_x = rect.x + 4.0;
        let check_y = rect.y + y_offset + (style.row_height - font_size) * 0.5;
        ctx.text(
            "\u{2713}",
            Vec2::new(check_x, check_y),
            font_size,
            colors.text,
        );
    }

    // Label
    if let Some(label) = item.label() {
        let label_x = rect.x + style.padding_h + 16.0;
        let label_y = rect.y + y_offset + (style.row_height - font_size) * 0.5;
        let color = if item.enabled {
            colors.text
        } else {
            colors.disabled
        };
        ctx.text(label, Vec2::new(label_x, label_y), font_size, color);
    }

    // Shortcut
    if let Some(shortcut) = item.shortcut() {
        let shortcut_width = shortcut.len() as f32 * char_width;
        let shortcut_x = rect.x + rect.width - style.padding_h - shortcut_width - 16.0;
        let shortcut_y = rect.y + y_offset + (style.row_height - font_size) * 0.5;
        let color = if item.enabled {
            colors.shortcut
        } else {
            colors.disabled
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
        let arrow_x = rect.x + rect.width - style.padding_h - 8.0;
        let arrow_y = rect.y + y_offset + (style.row_height - font_size) * 0.5;
        let color = if item.enabled {
            colors.text
        } else {
            colors.disabled
        };
        ctx.text(
            "\u{25B6}",
            Vec2::new(arrow_x, arrow_y),
            font_size * 0.7,
            color,
        );
    }
}

/// Draws a separator line.
pub fn draw_separator(ctx: &mut DrawContext, rect: Rect, y_offset: f32, separator_height: f32) {
    let theme = ctx.theme;
    let sep_y = rect.y + y_offset + separator_height * 0.5;
    let sep_rect = Rect::new(rect.x + 4.0, sep_y, rect.width - 8.0, theme.border_width);
    ctx.rect(sep_rect, theme.border);
}

/// Draws all menu items in a list.
pub fn draw_menu_items(
    ctx: &mut DrawContext,
    items: &[MenuItem],
    rect: Rect,
    hovered_index: Option<usize>,
    style: &MenuStyle,
) {
    let theme = ctx.theme;
    let font_size = theme.font_size;
    let char_width = font_size * 0.6;
    let colors = get_menu_colors(theme, style);

    let mut y_offset = 0.0;

    for (i, item) in items.iter().enumerate() {
        if item.is_separator() {
            draw_separator(ctx, rect, y_offset, style.separator_height);
            y_offset += style.separator_height;
            continue;
        }

        let is_hovered = hovered_index == Some(i);
        draw_menu_item(
            ctx, item, rect, y_offset, is_hovered, style, &colors, char_width,
        );
        y_offset += style.row_height;
    }
}

/// Draws a complete menu (shadow, background, items) at a position.
pub fn draw_menu(
    ctx: &mut DrawContext,
    items: &[MenuItem],
    position: Vec2,
    hovered_index: Option<usize>,
    style: &MenuStyle,
    config: &MenuLayoutConfig,
) {
    let theme = ctx.theme;
    let font_size = theme.font_size;

    let width = calculate_menu_width(items, font_size, config);
    let height = calculate_menu_height(items, config);
    let rect = Rect::new(position.x, position.y, width, height);

    draw_menu_shadow(ctx, rect);
    draw_menu_background(ctx, rect, style);
    draw_menu_items(ctx, items, rect, hovered_index, style);
}

/// Draws a submenu (simpler shadow, same content).
pub fn draw_submenu(
    ctx: &mut DrawContext,
    items: &[MenuItem],
    position: Vec2,
    hovered_index: Option<usize>,
    style: &MenuStyle,
    config: &MenuLayoutConfig,
) {
    let theme = ctx.theme;
    let font_size = theme.font_size;

    let width = calculate_menu_width(items, font_size, config);
    let height = calculate_menu_height(items, config);
    let rect = Rect::new(position.x, position.y, width, height);

    draw_submenu_shadow(ctx, rect);
    draw_menu_background(ctx, rect, style);
    draw_menu_items(ctx, items, rect, hovered_index, style);
}
