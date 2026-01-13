//! Flat list rendering and header drawing for the asset browser.

#![allow(clippy::too_many_arguments)]

use glam::Vec2;
use vibe_ui::draw::DrawContext;
use vibe_ui::theme::Color;
use vibe_ui::widget::Rect;

use super::browser::AssetBrowser;
use super::types::{AssetFilter, AssetType};

impl AssetBrowser {
    /// Draws the header area (search box and filter buttons).
    pub(super) fn draw_header(&self, ctx: &mut DrawContext, font_size: f32) {
        let theme = ctx.theme;
        let text_color = self.text_color.unwrap_or(theme.foreground);

        // =========================================================================
        // Draw Search Box
        // =========================================================================
        let search_rect = self.search_box_rect();
        let search_bg = if self.search_focused {
            theme.background_active
        } else if self.search_hovered {
            theme.background_hover
        } else {
            theme.background_secondary
        };
        ctx.rounded_rect(search_rect, search_bg, theme.border_radius);

        // Draw search border
        let search_border = if self.search_focused {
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
        if self.search_query.is_empty() {
            ctx.text(
                "Search assets...",
                Vec2::new(text_x, text_y),
                font_size,
                theme.foreground_disabled,
            );
        } else {
            ctx.text(
                &self.search_query,
                Vec2::new(text_x, text_y),
                font_size,
                text_color,
            );
        }

        // Draw cursor if focused
        if self.search_focused {
            let char_width = font_size * 0.6;
            let cursor_x = text_x + (self.search_cursor as f32 * char_width);
            let cursor_rect =
                Rect::new(cursor_x, search_rect.y + 4.0, 1.0, search_rect.height - 8.0);
            ctx.rect(cursor_rect, theme.foreground);
        }

        // =========================================================================
        // Draw Clear Button
        // =========================================================================
        if !self.search_query.is_empty() {
            let clear_rect = self.clear_button_rect();
            let clear_bg = if self.clear_hovered {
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
                if self.clear_hovered {
                    theme.foreground
                } else {
                    theme.foreground_secondary
                },
            );
        }

        // =========================================================================
        // Draw Filter Buttons
        // =========================================================================
        for (i, filter) in AssetFilter::all_filters().iter().enumerate() {
            let btn_rect = self.filter_button_rect(i);
            let is_active = self.active_filter == *filter;
            let is_hovered = self.filter_hovered == Some(i);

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

            let label = filter.label();
            let label_width = label.len() as f32 * font_size * 0.6;
            ctx.text(
                label,
                Vec2::new(
                    btn_rect.x + (btn_rect.width - label_width) * 0.5,
                    btn_rect.y + (btn_rect.height - font_size) * 0.5,
                ),
                font_size,
                btn_text_color,
            );
        }
    }

    /// Draws the flat filtered results list.
    pub(super) fn draw_flat_list(
        &self,
        ctx: &mut DrawContext,
        content_rect: Rect,
        text_color: Color,
        selection_color: Color,
        hover_color: Color,
        font_size: f32,
        hscroll: f32,
    ) {
        let theme = ctx.theme;

        // Calculate visible range for efficiency
        let first_visible = (self.scroll_offset / self.row_height).floor() as usize;
        let visible_count = ((content_rect.height / self.row_height).ceil() as usize) + 1;
        let last_visible = (first_visible + visible_count).min(self.filtered_results.len());

        // Draw flat filtered results (only visible rows)
        for row_idx in first_visible..last_visible {
            let asset_idx = self.filtered_results[row_idx];
            if let Some(asset) = self.flat_assets.get(asset_idx) {
                let row_y =
                    content_rect.y + (row_idx as f32 * self.row_height) - self.scroll_offset;
                let row_rect =
                    Rect::new(content_rect.x, row_y, content_rect.width, self.row_height);

                // Draw selection/hover background
                if self.selected.as_ref() == Some(&asset.path) {
                    ctx.rect(row_rect, selection_color);
                } else if self.hovered == Some(row_idx) {
                    ctx.rect(row_rect, hover_color);
                }

                // Draw icon or thumbnail (apply horizontal scroll)
                let icon_x = content_rect.x + Self::PADDING - hscroll;
                let icon_y = row_y + (self.row_height - font_size) * 0.5;

                // Check if we should draw a thumbnail for this asset (images and meshes)
                let supports_thumbnail = matches!(
                    asset.asset_type,
                    AssetType::Png | AssetType::Jpg | AssetType::Gltf | AssetType::Glb
                );
                let thumbnail_drawn = if self.show_thumbnails && supports_thumbnail {
                    if let Some((width, height, data)) = self.thumbnail_data.get(&asset.path) {
                        // Draw a colored rectangle representing the thumbnail
                        let thumb_size = font_size;
                        let thumb_rect = Rect::new(icon_x, icon_y, thumb_size, thumb_size);
                        // Calculate average color from thumbnail data
                        let avg_color = Self::average_color_from_rgba(data, *width, *height);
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
                        font_size,
                        theme.foreground_secondary,
                    );
                }

                // Draw relative path with highlighted matches
                let path_x = icon_x + font_size * 1.5;
                let display_text = &asset.relative_path;

                // Find match ranges for highlighting
                let match_ranges = Self::find_match_ranges(display_text, &self.search_query);

                if match_ranges.is_empty() {
                    // No matches to highlight, just draw the text
                    ctx.text(
                        display_text,
                        Vec2::new(path_x, icon_y),
                        font_size,
                        text_color,
                    );
                } else {
                    // Draw text with highlighted matches
                    let char_width = font_size * 0.6;
                    let mut last_end = 0;

                    for (match_start, match_end) in &match_ranges {
                        // Draw text before match
                        if *match_start > last_end {
                            let before_text = &display_text[last_end..*match_start];
                            let before_x = path_x + (last_end as f32 * char_width);
                            ctx.text(
                                before_text,
                                Vec2::new(before_x, icon_y),
                                font_size,
                                text_color,
                            );
                        }

                        // Draw highlight background
                        let highlight_x = path_x + (*match_start as f32 * char_width);
                        let highlight_width = (*match_end - *match_start) as f32 * char_width;
                        let highlight_rect = Rect::new(
                            highlight_x,
                            row_y + 2.0,
                            highlight_width,
                            self.row_height - 4.0,
                        );
                        ctx.rect(highlight_rect, theme.accent.with_alpha(0.3));

                        // Draw matched text
                        let match_text = &display_text[*match_start..*match_end];
                        ctx.text(
                            match_text,
                            Vec2::new(highlight_x, icon_y),
                            font_size,
                            theme.accent,
                        );

                        last_end = *match_end;
                    }

                    // Draw remaining text after last match
                    if last_end < display_text.len() {
                        let after_text = &display_text[last_end..];
                        let after_x = path_x + (last_end as f32 * char_width);
                        ctx.text(
                            after_text,
                            Vec2::new(after_x, icon_y),
                            font_size,
                            text_color,
                        );
                    }
                }
            }
        }
    }

    /// Draws the scrollbars.
    pub(super) fn draw_scrollbars(&self, ctx: &mut DrawContext) {
        let theme = ctx.theme;

        // =========================================================================
        // Draw Vertical Scrollbar
        // =========================================================================
        if self.needs_scrollbar() {
            let track = self.scrollbar_track_rect();
            let thumb = self.scrollbar_thumb_rect();

            // Track background
            ctx.rounded_rect(track, theme.background, theme.border_radius_small);

            // Thumb
            let thumb_color = if self.dragging_scrollbar {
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

        // =========================================================================
        // Draw Horizontal Scrollbar
        // =========================================================================
        if self.needs_hscrollbar() {
            let track = self.hscrollbar_track_rect();
            let thumb = self.hscrollbar_thumb_rect();

            // Track background
            ctx.rounded_rect(track, theme.background, theme.border_radius_small);

            // Thumb
            let thumb_color = if self.dragging_hscrollbar {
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
}
