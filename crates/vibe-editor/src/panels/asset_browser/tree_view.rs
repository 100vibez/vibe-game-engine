//! Directory tree rendering for the asset browser.

#![allow(clippy::too_many_arguments)]

use glam::Vec2;
use vibe_ui::draw::DrawContext;
use vibe_ui::theme::Color;
use vibe_ui::widget::Rect;

use super::browser::AssetBrowser;
use super::types::{AssetEntry, AssetType};

impl AssetBrowser {
    /// Draws the tree view of assets.
    pub(super) fn draw_tree_view(
        &self,
        ctx: &mut DrawContext,
        content_rect: Rect,
        text_color: Color,
        selection_color: Color,
        hover_color: Color,
        font_size: f32,
        hscroll: f32,
    ) {
        let mut y_offset = 0.0;
        let mut visible_row = 0;

        draw_entries(
            self,
            &self.entries,
            ctx,
            content_rect,
            &mut y_offset,
            &mut visible_row,
            0,
            text_color,
            selection_color,
            hover_color,
            font_size,
            self.scroll_offset,
            hscroll,
        );
    }

    /// Calculates the average color from RGBA pixel data.
    ///
    /// Samples pixels from the thumbnail data to compute an average color
    /// that represents the image content for display as a colored rectangle.
    /// Skips transparent pixels (alpha < 128) to avoid including background.
    pub(super) fn average_color_from_rgba(data: &[u8], width: u32, height: u32) -> Color {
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
                let alpha = data[offset + 3];
                // Skip transparent pixels (background)
                if alpha >= 128 {
                    r_sum += data[offset] as u64;
                    g_sum += data[offset + 1] as u64;
                    b_sum += data[offset + 2] as u64;
                    count += 1;
                }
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
}

/// Recursively draws asset entries in tree form.
#[allow(clippy::too_many_arguments)]
fn draw_entries(
    browser: &AssetBrowser,
    entries: &[AssetEntry],
    ctx: &mut DrawContext,
    content_rect: Rect,
    y_offset: &mut f32,
    visible_row: &mut usize,
    depth: usize,
    text_color: Color,
    selection_color: Color,
    hover_color: Color,
    font_size: f32,
    scroll_offset: f32,
    hscroll_offset: f32,
) {
    let theme = ctx.theme;

    for entry in entries {
        // Calculate row position with scroll offset
        let row_y = content_rect.y + *y_offset - scroll_offset;
        let row_rect = Rect::new(
            content_rect.x,
            row_y,
            content_rect.width,
            browser.row_height,
        );

        // Only draw if row is visible (within content bounds)
        let is_visible = row_y + browser.row_height > content_rect.y
            && row_y < content_rect.y + content_rect.height;

        if is_visible {
            // Draw selection/hover background
            if browser.selected.as_ref() == Some(&entry.path) {
                ctx.rect(row_rect, selection_color);
            } else if browser.hovered == Some(*visible_row) {
                ctx.rect(row_rect, hover_color);
            }

            // Apply horizontal scroll to x positions
            let indent_x = content_rect.x + (depth as f32 * browser.indent) - hscroll_offset;

            // Draw expand/collapse arrow for folders with children
            if entry.is_folder() && entry.has_children() {
                let arrow = if entry.expanded {
                    "\u{25BC}"
                } else {
                    "\u{25B6}"
                };
                let arrow_x = indent_x + browser.indent * 0.25;
                let arrow_y = row_rect.y + (browser.row_height - font_size) * 0.5;
                ctx.text(
                    arrow,
                    Vec2::new(arrow_x, arrow_y),
                    font_size * 0.8,
                    theme.foreground_secondary,
                );
            }

            // Draw icon and label
            let label_x = indent_x + browser.indent;
            let label_y = row_rect.y + (browser.row_height - font_size) * 0.5;

            // Check if we should draw a thumbnail for this asset (images and meshes)
            let supports_thumbnail = matches!(
                entry.asset_type,
                AssetType::Png | AssetType::Jpg | AssetType::Gltf | AssetType::Glb
            );

            let thumbnail_drawn = if browser.show_thumbnails && supports_thumbnail {
                match browser.thumbnail_data.get(&entry.path) {
                    Some((width, height, data)) => {
                        // Draw a colored rectangle representing the thumbnail
                        // Use a larger size than font_size for better visibility
                        let thumb_size = (font_size * 1.2).max(16.0);
                        let thumb_rect = Rect::new(label_x, label_y - 2.0, thumb_size, thumb_size);
                        // Calculate average color from thumbnail data
                        let avg_color =
                            AssetBrowser::average_color_from_rgba(data, *width, *height);
                        ctx.rect(thumb_rect, avg_color);
                        // Draw a border around the thumbnail
                        ctx.rect_outline(thumb_rect, theme.border, 1.0);
                        true
                    }
                    None => false,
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
                    font_size,
                    theme.foreground_secondary,
                );
            }

            // Draw name
            let name_x = label_x + font_size * 1.5;
            ctx.text(
                &entry.name,
                Vec2::new(name_x, label_y),
                font_size,
                text_color,
            );
        }

        // Always update row tracking (even for non-visible rows)
        *y_offset += browser.row_height;
        *visible_row += 1;

        // Draw children if expanded
        if entry.expanded && !entry.children.is_empty() {
            draw_entries(
                browser,
                &entry.children,
                ctx,
                content_rect,
                y_offset,
                visible_row,
                depth + 1,
                text_color,
                selection_color,
                hover_color,
                font_size,
                scroll_offset,
                hscroll_offset,
            );
        }
    }
}
