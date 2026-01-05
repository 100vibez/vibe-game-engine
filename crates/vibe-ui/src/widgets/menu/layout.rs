//! Menu layout calculations.
//!
//! This module provides functions for measuring and positioning menu elements:
//! - Height calculations for menus
//! - Item position lookups
//! - Submenu rect calculations
//! - Menu bar title positioning

use glam::Vec2;

use crate::widget::Rect;

use super::item::MenuItem;

/// Configuration for menu layout calculations.
#[derive(Debug, Clone, Copy)]
pub struct MenuLayoutConfig {
    /// Height of each menu item row.
    pub row_height: f32,
    /// Height of separator items.
    pub separator_height: f32,
    /// Horizontal padding.
    pub padding_h: f32,
    /// Minimum width of the menu.
    pub min_width: f32,
}

impl Default for MenuLayoutConfig {
    fn default() -> Self {
        Self {
            row_height: 24.0,
            separator_height: 8.0,
            padding_h: 12.0,
            min_width: 150.0,
        }
    }
}

/// Calculates the total height of a menu based on its items.
#[must_use]
pub fn calculate_menu_height(items: &[MenuItem], config: &MenuLayoutConfig) -> f32 {
    items
        .iter()
        .map(|item| {
            if item.is_separator() {
                config.separator_height
            } else {
                config.row_height
            }
        })
        .sum()
}

/// Finds the item index at a given Y position (relative to menu top).
#[must_use]
pub fn item_at_y(items: &[MenuItem], y: f32, config: &MenuLayoutConfig) -> Option<usize> {
    let mut current_y = 0.0;
    for (i, item) in items.iter().enumerate() {
        let height = if item.is_separator() {
            config.separator_height
        } else {
            config.row_height
        };

        if y >= current_y && y < current_y + height {
            return Some(i);
        }
        current_y += height;
    }
    None
}

/// Gets the Y offset for a given item index.
#[must_use]
pub fn item_y_offset(items: &[MenuItem], index: usize, config: &MenuLayoutConfig) -> f32 {
    let mut y = 0.0;
    for (i, item) in items.iter().enumerate() {
        if i == index {
            break;
        }
        y += if item.is_separator() {
            config.separator_height
        } else {
            config.row_height
        };
    }
    y
}

/// Calculates the width of a menu based on its items.
#[must_use]
pub fn calculate_menu_width(items: &[MenuItem], font_size: f32, config: &MenuLayoutConfig) -> f32 {
    let char_width = font_size * 0.6;

    let mut max_label_width = 0.0f32;
    let mut max_shortcut_width = 0.0f32;

    for item in items {
        if let Some(label) = item.label() {
            let label_width = label.len() as f32 * char_width;
            max_label_width = max_label_width.max(label_width);
        }
        if let Some(shortcut) = item.shortcut() {
            let shortcut_width = shortcut.len() as f32 * char_width;
            max_shortcut_width = max_shortcut_width.max(shortcut_width);
        }
    }

    let arrow_space = 20.0;
    let shortcut_gap = if max_shortcut_width > 0.0 { 24.0 } else { 0.0 };

    (max_label_width + max_shortcut_width + shortcut_gap + arrow_space + config.padding_h * 2.0)
        .max(config.min_width)
}

/// Calculates the rect for a menu at a given position.
#[must_use]
pub fn calculate_menu_rect(
    items: &[MenuItem],
    position: Vec2,
    font_size: f32,
    config: &MenuLayoutConfig,
) -> Rect {
    let width = calculate_menu_width(items, font_size, config);
    let height = calculate_menu_height(items, config);
    Rect::new(position.x, position.y, width, height)
}

/// Configuration for menu bar layout calculations.
#[derive(Debug, Clone, Copy)]
pub struct MenuBarLayoutConfig {
    /// Height of the menu bar.
    pub bar_height: f32,
    /// Horizontal padding around menu titles.
    pub title_padding: f32,
    /// Spacing between menu titles.
    pub title_spacing: f32,
}

impl Default for MenuBarLayoutConfig {
    fn default() -> Self {
        Self {
            bar_height: 26.0,
            title_padding: 12.0,
            title_spacing: 2.0,
        }
    }
}

/// Calculates the X position of a menu title.
#[must_use]
pub fn title_x_position(
    titles: &[String],
    index: usize,
    font_size: f32,
    config: &MenuBarLayoutConfig,
) -> f32 {
    let char_width = font_size * 0.6;
    let mut x = config.title_spacing;
    for (i, title) in titles.iter().enumerate() {
        if i == index {
            break;
        }
        x += title.len() as f32 * char_width + config.title_padding * 2.0 + config.title_spacing;
    }
    x
}

/// Calculates the width of a menu title.
#[must_use]
pub fn title_width(title: &str, font_size: f32, config: &MenuBarLayoutConfig) -> f32 {
    let char_width = font_size * 0.6;
    title.len() as f32 * char_width + config.title_padding * 2.0
}

/// Finds which menu title is at a given X position.
#[must_use]
pub fn title_at_x(
    titles: &[String],
    x: f32,
    font_size: f32,
    config: &MenuBarLayoutConfig,
) -> Option<usize> {
    let char_width = font_size * 0.6;
    let mut current_x = config.title_spacing;
    for (i, title) in titles.iter().enumerate() {
        let width = title.len() as f32 * char_width + config.title_padding * 2.0;
        if x >= current_x && x < current_x + width {
            return Some(i);
        }
        current_x += width + config.title_spacing;
    }
    None
}

/// Calculates the total width of the menu bar.
#[must_use]
pub fn calculate_menubar_width(
    titles: &[String],
    font_size: f32,
    config: &MenuBarLayoutConfig,
) -> f32 {
    let char_width = font_size * 0.6;
    let titles_width: f32 = titles
        .iter()
        .map(|title| title.len() as f32 * char_width + config.title_padding * 2.0)
        .sum();

    let total_spacing = config.title_spacing * (titles.len() + 1) as f32;
    titles_width + total_spacing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_menu_height() {
        let config = MenuLayoutConfig::default();
        let items = vec![
            MenuItem::action("a", "Item A"),
            MenuItem::separator(),
            MenuItem::action("b", "Item B"),
            MenuItem::action("c", "Item C"),
        ];

        // 3 items * 24 + 1 separator * 8 = 80
        assert_eq!(calculate_menu_height(&items, &config), 80.0);
    }

    #[test]
    fn test_item_at_y() {
        let config = MenuLayoutConfig::default();
        let items = vec![
            MenuItem::action("a", "Item A"),
            MenuItem::separator(),
            MenuItem::action("b", "Item B"),
        ];

        // First item (row_height = 24)
        assert_eq!(item_at_y(&items, 10.0, &config), Some(0));

        // Separator (separator_height = 8)
        assert_eq!(item_at_y(&items, 26.0, &config), Some(1));

        // Third item
        assert_eq!(item_at_y(&items, 36.0, &config), Some(2));

        // Out of bounds
        assert_eq!(item_at_y(&items, 100.0, &config), None);
    }

    #[test]
    fn test_item_y_offset() {
        let config = MenuLayoutConfig::default();
        let items = vec![
            MenuItem::action("a", "Item A"),
            MenuItem::separator(),
            MenuItem::action("b", "Item B"),
        ];

        assert_eq!(item_y_offset(&items, 0, &config), 0.0);
        assert_eq!(item_y_offset(&items, 1, &config), 24.0);
        assert_eq!(item_y_offset(&items, 2, &config), 32.0); // 24 + 8
    }

    #[test]
    fn test_title_at_x() {
        let config = MenuBarLayoutConfig::default();
        let titles = vec!["File".to_string(), "Edit".to_string(), "View".to_string()];
        let font_size = 14.0;

        // Should find first title
        let result = title_at_x(&titles, 10.0, font_size, &config);
        assert_eq!(result, Some(0));

        // Out of bounds
        let result = title_at_x(&titles, 1000.0, font_size, &config);
        assert_eq!(result, None);
    }
}
