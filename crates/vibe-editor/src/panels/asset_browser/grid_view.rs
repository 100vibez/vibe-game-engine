//! Flat list view rendering for the asset browser.
//!
//! This module handles drawing the flat filtered list view of assets
//! (shown when search is active or a filter is applied).

use std::collections::HashMap;
use std::path::PathBuf;

use glam::Vec2;

use vibe_ui::draw::DrawContext;
use vibe_ui::theme::Color;
use vibe_ui::widget::Rect;

use super::tree_view::average_color_from_rgba;
use super::types::{AssetType, FlatAssetEntry};

/// Padding around UI elements.
const PADDING: f32 = 4.0;

/// Parameters for drawing the flat list view.
pub struct FlatViewParams<'a> {
    /// The filtered asset indices.
    pub filtered_results: &'a [usize],
    /// All flat assets.
    pub flat_assets: &'a [FlatAssetEntry],
    /// Content rectangle (clipped area for drawing).
    pub content_rect: Rect,
    /// Row height in pixels.
    pub row_height: f32,
    /// Vertical scroll offset.
    pub scroll_offset_y: f32,
    /// Horizontal scroll offset.
    pub scroll_offset_x: f32,
    /// Currently selected asset path.
    pub selected: Option<&'a PathBuf>,
    /// Currently hovered row index.
    pub hovered: Option<usize>,
    /// Search query for highlighting matches.
    pub search_query: &'a str,
    /// Text color.
    pub text_color: Color,
    /// Selection highlight color.
    pub selection_color: Color,
    /// Hover highlight color.
    pub hover_color: Color,
    /// Font size.
    pub font_size: f32,
    /// Whether to show thumbnails.
    pub show_thumbnails: bool,
    /// Thumbnail data cache.
    pub thumbnail_data: &'a HashMap<PathBuf, (u32, u32, Vec<u8>)>,
}

/// Draws the flat filtered list view of assets.
///
/// This function renders a flat list of filtered assets with:
/// - Icons or thumbnails
/// - Relative path display
/// - Search match highlighting
/// - Selection and hover highlighting
pub fn draw_flat_view(ctx: &mut DrawContext, params: &FlatViewParams<'_>) {
    let theme = ctx.theme;

    // Calculate visible range for efficiency
    let first_visible = (params.scroll_offset_y / params.row_height).floor() as usize;
    let visible_count = ((params.content_rect.height / params.row_height).ceil() as usize) + 1;
    let last_visible = (first_visible + visible_count).min(params.filtered_results.len());

    // Draw flat filtered results (only visible rows)
    for row_idx in first_visible..last_visible {
        let asset_idx = params.filtered_results[row_idx];
        if let Some(asset) = params.flat_assets.get(asset_idx) {
            let row_y = params.content_rect.y + (row_idx as f32 * params.row_height)
                - params.scroll_offset_y;
            let row_rect = Rect::new(
                params.content_rect.x,
                row_y,
                params.content_rect.width,
                params.row_height,
            );

            // Draw selection/hover background
            if params.selected == Some(&asset.path) {
                ctx.rect(row_rect, params.selection_color);
            } else if params.hovered == Some(row_idx) {
                ctx.rect(row_rect, params.hover_color);
            }

            // Draw icon or thumbnail (apply horizontal scroll)
            let icon_x = params.content_rect.x + PADDING - params.scroll_offset_x;
            let icon_y = row_y + (params.row_height - params.font_size) * 0.5;

            // Check if we should draw a thumbnail for this image asset
            let is_image = matches!(asset.asset_type, AssetType::Png | AssetType::Jpg);
            let thumbnail_drawn = if params.show_thumbnails && is_image {
                if let Some((width, height, data)) = params.thumbnail_data.get(&asset.path) {
                    // Draw a colored rectangle representing the thumbnail
                    let thumb_size = params.font_size;
                    let thumb_rect = Rect::new(icon_x, icon_y, thumb_size, thumb_size);
                    // Calculate average color from thumbnail data
                    let avg_color = average_color_from_rgba(data, *width, *height);
                    ctx.rect(thumb_rect, avg_color);
                    // Draw a border around the thumbnail
                    ctx.rect_outline(thumb_rect, theme.border, 1.0);
                    true
                } else {
                    false
                }
            } else {
                false
            };

            // Draw icon if thumbnail was not drawn
            if !thumbnail_drawn {
                let icon = asset.asset_type.icon();
                ctx.text(
                    icon,
                    Vec2::new(icon_x, icon_y),
                    params.font_size,
                    theme.foreground_secondary,
                );
            }

            // Draw relative path with highlighted matches
            let path_x = icon_x + params.font_size * 1.5;
            let display_text = &asset.relative_path;

            // Find match ranges for highlighting
            let match_ranges = find_match_ranges(display_text, params.search_query);

            if match_ranges.is_empty() {
                // No matches to highlight, just draw the text
                ctx.text(
                    display_text,
                    Vec2::new(path_x, icon_y),
                    params.font_size,
                    params.text_color,
                );
            } else {
                // Draw text with highlighted matches
                draw_highlighted_text(
                    ctx,
                    display_text,
                    &match_ranges,
                    path_x,
                    icon_y,
                    row_y,
                    params.row_height,
                    params.font_size,
                    params.text_color,
                );
            }
        }
    }
}

/// Draws text with highlighted match ranges.
fn draw_highlighted_text(
    ctx: &mut DrawContext,
    text: &str,
    match_ranges: &[(usize, usize)],
    x: f32,
    y: f32,
    row_y: f32,
    row_height: f32,
    font_size: f32,
    text_color: Color,
) {
    let theme = ctx.theme;
    let char_width = font_size * 0.6;
    let mut last_end = 0;

    for (match_start, match_end) in match_ranges {
        // Draw text before match
        if *match_start > last_end {
            let before_text = &text[last_end..*match_start];
            let before_x = x + (last_end as f32 * char_width);
            ctx.text(before_text, Vec2::new(before_x, y), font_size, text_color);
        }

        // Draw highlight background
        let highlight_x = x + (*match_start as f32 * char_width);
        let highlight_width = (*match_end - *match_start) as f32 * char_width;
        let highlight_rect = Rect::new(highlight_x, row_y + 2.0, highlight_width, row_height - 4.0);
        ctx.rect(highlight_rect, theme.accent.with_alpha(0.3));

        // Draw matched text
        let match_text = &text[*match_start..*match_end];
        ctx.text(
            match_text,
            Vec2::new(highlight_x, y),
            font_size,
            theme.accent,
        );

        last_end = *match_end;
    }

    // Draw remaining text after last match
    if last_end < text.len() {
        let after_text = &text[last_end..];
        let after_x = x + (last_end as f32 * char_width);
        ctx.text(after_text, Vec2::new(after_x, y), font_size, text_color);
    }
}

/// Finds matching ranges in text for highlighting.
///
/// # Arguments
/// * `text` - The text to search in
/// * `query` - The search query (case-insensitive)
///
/// # Returns
/// A vector of (start, end) byte ranges for each match.
fn find_match_ranges(text: &str, query: &str) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }

    let text_lower = text.to_lowercase();
    let query_lower = query.to_lowercase();
    let mut ranges = Vec::new();
    let mut start = 0;

    while let Some(pos) = text_lower[start..].find(&query_lower) {
        let match_start = start + pos;
        let match_end = match_start + query.len();
        ranges.push((match_start, match_end));
        start = match_end;
    }

    ranges
}

/// Parameters for drawing the search header.
pub struct HeaderParams<'a> {
    /// Panel rectangle.
    pub panel_rect: Rect,
    /// Search query text.
    pub search_query: &'a str,
    /// Search cursor position.
    pub search_cursor: usize,
    /// Whether search box is focused.
    pub search_focused: bool,
    /// Whether search box is hovered.
    pub search_hovered: bool,
    /// Whether clear button is hovered.
    pub clear_hovered: bool,
    /// Filter button hovered index (0-4).
    pub filter_hovered: Option<usize>,
    /// Current active filter index.
    pub active_filter_index: usize,
    /// Filter labels.
    pub filter_labels: &'a [&'static str],
}

/// Height of the search bar row.
pub const SEARCH_ROW_HEIGHT: f32 = 28.0;

/// Height of the filter buttons row.
pub const FILTER_ROW_HEIGHT: f32 = 26.0;

/// Total header height.
pub const HEADER_HEIGHT: f32 = SEARCH_ROW_HEIGHT + FILTER_ROW_HEIGHT + PADDING * 2.0;

/// Calculates the search box rectangle.
pub fn search_box_rect(panel_rect: Rect) -> Rect {
    Rect::new(
        panel_rect.x + PADDING,
        panel_rect.y + PADDING,
        panel_rect.width - PADDING * 2.0 - 24.0, // Leave room for clear button
        SEARCH_ROW_HEIGHT - PADDING,
    )
}

/// Calculates the clear button rectangle.
pub fn clear_button_rect(panel_rect: Rect) -> Rect {
    Rect::new(
        panel_rect.x + panel_rect.width - PADDING - 20.0,
        panel_rect.y + PADDING,
        20.0,
        SEARCH_ROW_HEIGHT - PADDING,
    )
}

/// Calculates the rectangle for a filter button (0-4).
pub fn filter_button_rect(panel_rect: Rect, index: usize) -> Rect {
    let filter_y = panel_rect.y + SEARCH_ROW_HEIGHT + PADDING;
    let button_width = (panel_rect.width - PADDING * 2.0) / 5.0;

    Rect::new(
        panel_rect.x + PADDING + (index as f32 * button_width),
        filter_y,
        button_width - 2.0,
        FILTER_ROW_HEIGHT - PADDING,
    )
}

/// Draws the search box and filter buttons header.
pub fn draw_header(ctx: &mut DrawContext, params: &HeaderParams<'_>) {
    let theme = ctx.theme;
    let font_size = theme.font_size_small;

    // =========================================================================
    // Draw Search Box
    // =========================================================================
    let search_rect = search_box_rect(params.panel_rect);
    let search_bg = if params.search_focused {
        theme.background_active
    } else if params.search_hovered {
        theme.background_hover
    } else {
        theme.background_secondary
    };
    ctx.rounded_rect(search_rect, search_bg, theme.border_radius);

    // Draw search border
    let search_border = if params.search_focused {
        theme.border_focus
    } else {
        theme.border
    };
    ctx.rounded_rect_outline(search_rect, search_border, 1.0, theme.border_radius);

    // Draw search icon
    let search_icon = "\u{1F50D}"; // Magnifying glass
    ctx.text(
        search_icon,
        Vec2::new(search_rect.x + 4.0, search_rect.y + 4.0),
        font_size,
        theme.foreground_secondary,
    );

    // Draw search text or placeholder
    let text_x = search_rect.x + 20.0;
    let text_y = search_rect.y + (search_rect.height - font_size) * 0.5;
    if params.search_query.is_empty() {
        ctx.text(
            "Search assets...",
            Vec2::new(text_x, text_y),
            font_size,
            theme.foreground_disabled,
        );
    } else {
        ctx.text(
            params.search_query,
            Vec2::new(text_x, text_y),
            font_size,
            theme.foreground,
        );
    }

    // Draw cursor if focused
    if params.search_focused {
        let char_width = font_size * 0.6;
        let cursor_x = text_x + (params.search_cursor as f32 * char_width);
        let cursor_rect = Rect::new(cursor_x, search_rect.y + 4.0, 1.0, search_rect.height - 8.0);
        ctx.rect(cursor_rect, theme.foreground);
    }

    // =========================================================================
    // Draw Clear Button
    // =========================================================================
    if !params.search_query.is_empty() {
        let clear_rect = clear_button_rect(params.panel_rect);
        let clear_bg = if params.clear_hovered {
            theme.background_hover
        } else {
            Color::TRANSPARENT
        };
        ctx.rounded_rect(clear_rect, clear_bg, theme.border_radius);
        ctx.text(
            "X",
            Vec2::new(
                clear_rect.x + (clear_rect.width - font_size * 0.6) * 0.5,
                clear_rect.y + (clear_rect.height - font_size) * 0.5,
            ),
            font_size,
            if params.clear_hovered {
                theme.foreground
            } else {
                theme.foreground_secondary
            },
        );
    }

    // =========================================================================
    // Draw Filter Buttons
    // =========================================================================
    for (i, label) in params.filter_labels.iter().enumerate() {
        let btn_rect = filter_button_rect(params.panel_rect, i);
        let is_active = i == params.active_filter_index;
        let is_hovered = params.filter_hovered == Some(i);

        let btn_bg = if is_active {
            theme.accent
        } else if is_hovered {
            theme.background_hover
        } else {
            theme.background_secondary
        };

        ctx.rounded_rect(btn_rect, btn_bg, theme.border_radius);

        let btn_text_color = if is_active {
            Color::WHITE
        } else {
            theme.foreground_secondary
        };

        let label_width = label.len() as f32 * font_size * 0.6;
        ctx.text(
            *label,
            Vec2::new(
                btn_rect.x + (btn_rect.width - label_width) * 0.5,
                btn_rect.y + (btn_rect.height - font_size) * 0.5,
            ),
            font_size,
            btn_text_color,
        );
    }
}

/// Draws scrollbar tracks and thumbs.
pub struct ScrollbarParams {
    /// Vertical scrollbar track rectangle.
    pub vtrack: Option<Rect>,
    /// Vertical scrollbar thumb rectangle.
    pub vthumb: Option<Rect>,
    /// Horizontal scrollbar track rectangle.
    pub htrack: Option<Rect>,
    /// Horizontal scrollbar thumb rectangle.
    pub hthumb: Option<Rect>,
    /// Whether vertical scrollbar is being dragged.
    pub dragging_vscrollbar: bool,
    /// Whether horizontal scrollbar is being dragged.
    pub dragging_hscrollbar: bool,
}

/// Draws the scrollbars.
pub fn draw_scrollbars(ctx: &mut DrawContext, params: &ScrollbarParams) {
    let theme = ctx.theme;

    // Draw vertical scrollbar
    if let (Some(track), Some(thumb)) = (params.vtrack, params.vthumb) {
        // Track background
        ctx.rounded_rect(track, theme.background, theme.border_radius_small);

        // Thumb
        let thumb_color = if params.dragging_vscrollbar {
            theme.foreground
        } else {
            theme.border
        };

        // Inset thumb slightly for visual appeal
        let thumb_inset = Rect::new(
            thumb.x + 2.0,
            thumb.y + 2.0,
            thumb.width - 4.0,
            thumb.height - 4.0,
        );
        ctx.rounded_rect(thumb_inset, thumb_color, theme.border_radius_small);
    }

    // Draw horizontal scrollbar
    if let (Some(track), Some(thumb)) = (params.htrack, params.hthumb) {
        // Track background
        ctx.rounded_rect(track, theme.background, theme.border_radius_small);

        // Thumb
        let thumb_color = if params.dragging_hscrollbar {
            theme.foreground
        } else {
            theme.border
        };

        // Inset thumb slightly for visual appeal
        let thumb_inset = Rect::new(
            thumb.x + 2.0,
            thumb.y + 2.0,
            thumb.width - 4.0,
            thumb.height - 4.0,
        );
        ctx.rounded_rect(thumb_inset, thumb_color, theme.border_radius_small);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_find_match_ranges_empty() {
        let ranges = find_match_ranges("hello", "");
        assert!(ranges.is_empty());
    }

    #[test]
    fn test_find_match_ranges_single() {
        let ranges = find_match_ranges("hello world", "world");
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0], (6, 11));
    }

    #[test]
    fn test_find_match_ranges_multiple() {
        let ranges = find_match_ranges("test_test", "test");
        assert_eq!(ranges.len(), 2);
        assert_eq!(ranges[0], (0, 4));
        assert_eq!(ranges[1], (5, 9));
    }

    #[test]
    fn test_search_box_rect_dimensions() {
        let panel = Rect::new(0.0, 0.0, 300.0, 400.0);
        let search = search_box_rect(panel);
        assert!(search.width > 0.0);
        assert!(search.height > 0.0);
        assert!(search.x >= panel.x);
        assert!(search.y >= panel.y);
    }

    #[test]
    fn test_filter_button_rect_positions() {
        let panel = Rect::new(0.0, 0.0, 300.0, 400.0);

        // Each filter button should have increasing x positions
        let btn0 = filter_button_rect(panel, 0);
        let btn1 = filter_button_rect(panel, 1);
        let btn2 = filter_button_rect(panel, 2);

        assert!(btn1.x > btn0.x);
        assert!(btn2.x > btn1.x);
    }

    #[test]
    fn test_header_height_constant() {
        // Header height should be consistent
        assert_eq!(
            HEADER_HEIGHT,
            SEARCH_ROW_HEIGHT + FILTER_ROW_HEIGHT + PADDING * 2.0
        );
    }
}
