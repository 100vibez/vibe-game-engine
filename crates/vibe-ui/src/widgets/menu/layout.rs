//! Menu layout calculations.

use crate::widget::Rect;
use glam::Vec2;

use super::item::MenuItem;

/// Menu dimension metrics.
#[derive(Debug, Clone, Copy)]
pub struct MenuMetrics {
    /// Height of each menu item row.
    pub row_height: f32,
    /// Height of separator items.
    pub separator_height: f32,
    /// Horizontal padding.
    pub padding_h: f32,
    /// Minimum width of the menu.
    pub min_width: f32,
}

impl Default for MenuMetrics {
    fn default() -> Self {
        Self {
            row_height: 24.0,
            separator_height: 8.0,
            padding_h: 12.0,
            min_width: 150.0,
        }
    }
}

/// Calculates the total height of menu items.
pub fn calculate_menu_height(items: &[MenuItem], metrics: &MenuMetrics) -> f32 {
    items
        .iter()
        .map(|item| {
            if item.is_separator() {
                metrics.separator_height
            } else {
                metrics.row_height
            }
        })
        .sum()
}

/// Calculates the width of a menu based on its items.
pub fn calculate_menu_width(items: &[MenuItem], font_size: f32, metrics: &MenuMetrics) -> f32 {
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

    (max_label_width + max_shortcut_width + shortcut_gap + arrow_space + metrics.padding_h * 2.0)
        .max(metrics.min_width)
}

/// Calculates the rect for a menu at the given position.
pub fn calculate_menu_rect(
    items: &[MenuItem],
    position: Vec2,
    font_size: f32,
    metrics: &MenuMetrics,
) -> Rect {
    let width = calculate_menu_width(items, font_size, metrics);
    let height = calculate_menu_height(items, metrics);
    Rect::new(position.x, position.y, width, height)
}

/// Finds the item index at a given Y position (relative to menu top).
pub fn item_at_y(items: &[MenuItem], y: f32, metrics: &MenuMetrics) -> Option<usize> {
    let mut current_y = 0.0;
    for (i, item) in items.iter().enumerate() {
        let height = if item.is_separator() {
            metrics.separator_height
        } else {
            metrics.row_height
        };

        if y >= current_y && y < current_y + height {
            return Some(i);
        }
        current_y += height;
    }
    None
}

/// Gets the Y offset for a given item index.
pub fn item_y_offset(items: &[MenuItem], index: usize, metrics: &MenuMetrics) -> f32 {
    let mut y = 0.0;
    for (i, item) in items.iter().enumerate() {
        if i == index {
            break;
        }
        y += if item.is_separator() {
            metrics.separator_height
        } else {
            metrics.row_height
        };
    }
    y
}

/// Menu bar layout metrics.
#[derive(Debug, Clone, Copy)]
pub struct MenuBarMetrics {
    /// Height of the menu bar.
    pub bar_height: f32,
    /// Horizontal padding around menu titles.
    pub title_padding: f32,
    /// Spacing between menu titles.
    pub title_spacing: f32,
}

impl Default for MenuBarMetrics {
    fn default() -> Self {
        Self {
            bar_height: 26.0,
            title_padding: 12.0,
            title_spacing: 2.0,
        }
    }
}

/// Calculates the X position of a menu title in the menu bar.
pub fn title_x_position(
    menus: &[(String, super::dropdown::Menu)],
    index: usize,
    font_size: f32,
    metrics: &MenuBarMetrics,
) -> f32 {
    let char_width = font_size * 0.6;
    let mut x = metrics.title_spacing;
    for (i, (title, _)) in menus.iter().enumerate() {
        if i == index {
            break;
        }
        x += title.len() as f32 * char_width + metrics.title_padding * 2.0 + metrics.title_spacing;
    }
    x
}

/// Calculates the width of a menu title.
#[allow(dead_code)] // Public API for custom menu layout calculations
pub fn title_width(title: &str, font_size: f32, metrics: &MenuBarMetrics) -> f32 {
    let char_width = font_size * 0.6;
    title.len() as f32 * char_width + metrics.title_padding * 2.0
}

/// Finds which menu title is at a given X position.
pub fn title_at_x(
    menus: &[(String, super::dropdown::Menu)],
    x: f32,
    font_size: f32,
    metrics: &MenuBarMetrics,
) -> Option<usize> {
    let char_width = font_size * 0.6;
    let mut current_x = metrics.title_spacing;
    for (i, (title, _)) in menus.iter().enumerate() {
        let width = title.len() as f32 * char_width + metrics.title_padding * 2.0;
        if x >= current_x && x < current_x + width {
            return Some(i);
        }
        current_x += width + metrics.title_spacing;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_menu_height() {
        let metrics = MenuMetrics::default();
        let items = vec![
            MenuItem::action("a", "Item A"),
            MenuItem::separator(),
            MenuItem::action("b", "Item B"),
            MenuItem::action("c", "Item C"),
        ];

        // 3 items * 24 + 1 separator * 8 = 80
        assert_eq!(calculate_menu_height(&items, &metrics), 80.0);
    }

    #[test]
    fn test_item_at_y() {
        let metrics = MenuMetrics::default();
        let items = vec![
            MenuItem::action("a", "Item A"),
            MenuItem::separator(),
            MenuItem::action("b", "Item B"),
        ];

        // First item (row_height = 24)
        assert_eq!(item_at_y(&items, 10.0, &metrics), Some(0));

        // Separator (separator_height = 8)
        assert_eq!(item_at_y(&items, 26.0, &metrics), Some(1));

        // Third item
        assert_eq!(item_at_y(&items, 36.0, &metrics), Some(2));

        // Out of bounds
        assert_eq!(item_at_y(&items, 100.0, &metrics), None);
    }
}
