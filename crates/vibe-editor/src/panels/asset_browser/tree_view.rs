//! Directory tree view rendering for the asset browser.
//!
//! This module handles drawing the hierarchical tree view of assets.

use std::collections::HashMap;
use std::path::PathBuf;

use glam::Vec2;

use vibe_ui::draw::DrawContext;
use vibe_ui::theme::Color;
use vibe_ui::widget::Rect;

use super::types::{AssetEntry, AssetType};

/// Parameters for drawing the tree view.
pub struct TreeViewParams<'a> {
    /// The tree entries to draw.
    pub entries: &'a [AssetEntry],
    /// Content rectangle (clipped area for drawing).
    pub content_rect: Rect,
    /// Row height in pixels.
    pub row_height: f32,
    /// Indentation per level in pixels.
    pub indent: f32,
    /// Vertical scroll offset.
    pub scroll_offset_y: f32,
    /// Horizontal scroll offset.
    pub scroll_offset_x: f32,
    /// Currently selected asset path.
    pub selected: Option<&'a PathBuf>,
    /// Currently hovered row index.
    pub hovered: Option<usize>,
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

/// Draws the tree view of assets.
///
/// This function renders a hierarchical view of asset entries with:
/// - Expand/collapse arrows for folders
/// - Icons or thumbnails for assets
/// - Selection and hover highlighting
/// - Proper indentation based on depth
pub fn draw_tree_view(ctx: &mut DrawContext, params: &TreeViewParams<'_>) {
    let mut y_offset = 0.0;
    let mut visible_row = 0;

    draw_entries_recursive(
        ctx,
        params.entries,
        params,
        &mut y_offset,
        &mut visible_row,
        0,
    );
}

fn draw_entries_recursive(
    ctx: &mut DrawContext,
    entries: &[AssetEntry],
    params: &TreeViewParams<'_>,
    y_offset: &mut f32,
    visible_row: &mut usize,
    depth: usize,
) {
    let theme = ctx.theme;

    for entry in entries {
        // Calculate row position with scroll offset
        let row_y = params.content_rect.y + *y_offset - params.scroll_offset_y;
        let row_rect = Rect::new(
            params.content_rect.x,
            row_y,
            params.content_rect.width,
            params.row_height,
        );

        // Only draw if row is visible (within content bounds)
        let is_visible = row_y + params.row_height > params.content_rect.y
            && row_y < params.content_rect.y + params.content_rect.height;

        if is_visible {
            // Draw selection/hover background
            if params.selected == Some(&entry.path) {
                ctx.rect(row_rect, params.selection_color);
            } else if params.hovered == Some(*visible_row) {
                ctx.rect(row_rect, params.hover_color);
            }

            // Apply horizontal scroll to x positions
            let indent_x =
                params.content_rect.x + (depth as f32 * params.indent) - params.scroll_offset_x;

            // Draw expand/collapse arrow for folders with children
            if entry.is_folder() && entry.has_children() {
                let arrow = if entry.expanded {
                    "\u{25BC}" // Down arrow
                } else {
                    "\u{25B6}" // Right arrow
                };
                let arrow_x = indent_x + params.indent * 0.25;
                let arrow_y = row_rect.y + (params.row_height - params.font_size) * 0.5;
                ctx.text(
                    arrow,
                    Vec2::new(arrow_x, arrow_y),
                    params.font_size * 0.8,
                    theme.foreground_secondary,
                );
            }

            // Draw icon and label
            let label_x = indent_x + params.indent;
            let label_y = row_rect.y + (params.row_height - params.font_size) * 0.5;

            // Check if we should draw a thumbnail for this image asset
            let is_image = matches!(entry.asset_type, AssetType::Png | AssetType::Jpg);
            let thumbnail_drawn = if params.show_thumbnails && is_image {
                if let Some((width, height, data)) = params.thumbnail_data.get(&entry.path) {
                    // Draw a colored rectangle representing the thumbnail
                    let thumb_size = params.font_size;
                    let thumb_rect = Rect::new(label_x, label_y, thumb_size, thumb_size);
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
                let icon = entry.asset_type.icon();
                ctx.text(
                    icon,
                    Vec2::new(label_x, label_y),
                    params.font_size,
                    theme.foreground_secondary,
                );
            }

            // Draw name
            let name_x = label_x + params.font_size * 1.5;
            ctx.text(
                &entry.name,
                Vec2::new(name_x, label_y),
                params.font_size,
                params.text_color,
            );
        }

        // Always update row tracking (even for non-visible rows)
        *y_offset += params.row_height;
        *visible_row += 1;

        // Draw children if expanded
        if entry.expanded && !entry.children.is_empty() {
            draw_entries_recursive(
                ctx,
                &entry.children,
                params,
                y_offset,
                visible_row,
                depth + 1,
            );
        }
    }
}

/// Calculates the average color from RGBA pixel data.
///
/// Samples pixels from the thumbnail data to compute an average color
/// that represents the image content for display as a colored rectangle.
pub fn average_color_from_rgba(data: &[u8], width: u32, height: u32) -> Color {
    if data.is_empty() || width == 0 || height == 0 {
        return Color::from_rgba8(128, 128, 128, 255);
    }

    let total_pixels = (width * height) as usize;
    let expected_size = total_pixels * 4;

    if data.len() < expected_size {
        return Color::from_rgba8(128, 128, 128, 255);
    }

    // Sample a subset of pixels for performance (every 4th pixel)
    let sample_step = 4;
    let mut r_sum: u64 = 0;
    let mut g_sum: u64 = 0;
    let mut b_sum: u64 = 0;
    let mut count: u64 = 0;

    for i in (0..total_pixels).step_by(sample_step) {
        let offset = i * 4;
        if offset + 3 < data.len() {
            r_sum += u64::from(data[offset]);
            g_sum += u64::from(data[offset + 1]);
            b_sum += u64::from(data[offset + 2]);
            count += 1;
        }
    }

    if count == 0 {
        return Color::from_rgba8(128, 128, 128, 255);
    }

    Color::from_rgba8(
        (r_sum / count) as u8,
        (g_sum / count) as u8,
        (b_sum / count) as u8,
        255,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_average_color_empty_data() {
        let color = average_color_from_rgba(&[], 0, 0);
        // Should return gray fallback
        assert_eq!(color, Color::from_rgba8(128, 128, 128, 255));
    }

    #[test]
    fn test_average_color_insufficient_data() {
        // 2x2 image needs 16 bytes, provide only 8
        let data = vec![255, 0, 0, 255, 0, 255, 0, 255];
        let color = average_color_from_rgba(&data, 2, 2);
        // Should return gray fallback due to insufficient data
        assert_eq!(color, Color::from_rgba8(128, 128, 128, 255));
    }

    #[test]
    fn test_average_color_solid_red() {
        // 2x2 solid red image
        let data = vec![
            255, 0, 0, 255, // pixel 1: red
            255, 0, 0, 255, // pixel 2: red
            255, 0, 0, 255, // pixel 3: red
            255, 0, 0, 255, // pixel 4: red
        ];
        let color = average_color_from_rgba(&data, 2, 2);
        assert_eq!(color, Color::from_rgba8(255, 0, 0, 255));
    }

    #[test]
    fn test_average_color_mixed() {
        // 2x2 image: red, green, blue, white
        // Due to sampling every 4th pixel from a 4-pixel image,
        // only pixel 0 (red) is sampled
        let data = vec![
            255, 0, 0, 255, // pixel 0: red
            0, 255, 0, 255, // pixel 1: green
            0, 0, 255, 255, // pixel 2: blue
            255, 255, 255, 255, // pixel 3: white
        ];
        let color = average_color_from_rgba(&data, 2, 2);
        // With sample_step=4 on 4 pixels, only first pixel is sampled
        assert_eq!(color, Color::from_rgba8(255, 0, 0, 255));
    }
}
