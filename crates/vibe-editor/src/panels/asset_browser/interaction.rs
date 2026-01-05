//! Scroll state, hit testing, and hover/search state management.

#![allow(dead_code)]

use std::path::PathBuf;

use glam::Vec2;
use vibe_ui::widget::Rect;

use super::browser::AssetBrowser;
use super::types::{AssetBrowserEvent, AssetDragState, AssetType};

/// Minimum distance (in pixels) mouse must move to start a drag.
pub(super) const DRAG_THRESHOLD: f32 = 5.0;

impl AssetBrowser {
    // =========================================================================
    // Hit Testing
    // =========================================================================

    /// Calculates the search box rectangle.
    pub(super) fn search_box_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(
            rect.x + Self::PADDING,
            rect.y + Self::PADDING,
            rect.width - Self::PADDING * 2.0 - 24.0, // Leave room for clear button
            Self::SEARCH_ROW_HEIGHT - Self::PADDING,
        )
    }

    /// Calculates the clear button rectangle.
    pub(super) fn clear_button_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(
            rect.x + rect.width - Self::PADDING - 20.0,
            rect.y + Self::PADDING,
            20.0,
            Self::SEARCH_ROW_HEIGHT - Self::PADDING,
        )
    }

    /// Calculates the rectangle for a filter button (0-4).
    pub(super) fn filter_button_rect(&self, index: usize) -> Rect {
        let rect = self.base.rect;
        let filter_y = rect.y + Self::SEARCH_ROW_HEIGHT + Self::PADDING;
        let button_width = (rect.width - Self::PADDING * 2.0) / 5.0;

        Rect::new(
            rect.x + Self::PADDING + (index as f32 * button_width),
            filter_y,
            button_width - 2.0,
            Self::FILTER_ROW_HEIGHT - Self::PADDING,
        )
    }

    /// Calculates the content area rectangle (below header, excluding scrollbars).
    pub(super) fn content_rect(&self) -> Rect {
        let rect = self.base.rect;
        // Use raw dimensions to avoid circular dependency
        let (needs_vscroll, needs_hscroll) = self.scrollbar_visibility();
        let vscroll_width = if needs_vscroll {
            Self::SCROLLBAR_SIZE
        } else {
            0.0
        };
        let hscroll_height = if needs_hscroll {
            Self::SCROLLBAR_SIZE
        } else {
            0.0
        };
        Rect::new(
            rect.x,
            rect.y + self.header_height,
            rect.width - vscroll_width,
            rect.height - self.header_height - hscroll_height,
        )
    }

    /// Finds which entry is at the given Y position in tree mode.
    /// Returns (entry_id, depth, is_folder, is_on_arrow).
    pub(super) fn entry_at_y(&self, y: f32, click_x: f32) -> Option<(u64, usize, bool, bool)> {
        use super::types::AssetEntry;

        let row = (y / self.row_height).floor() as usize;
        let mut current_row = 0;

        fn find_recursive(
            entries: &[AssetEntry],
            target_row: usize,
            current: &mut usize,
            depth: usize,
            indent: f32,
            click_x: f32,
        ) -> Option<(u64, usize, bool, bool)> {
            for entry in entries {
                if *current == target_row {
                    // Check if click is on the arrow area
                    let arrow_start = depth as f32 * indent;
                    let arrow_end = arrow_start + indent;
                    let is_on_arrow =
                        click_x >= arrow_start && click_x < arrow_end && entry.is_folder();
                    return Some((entry.id, depth, entry.is_folder(), is_on_arrow));
                }
                *current += 1;

                if entry.expanded && !entry.children.is_empty() {
                    if let Some(result) = find_recursive(
                        &entry.children,
                        target_row,
                        current,
                        depth + 1,
                        indent,
                        click_x,
                    ) {
                        return Some(result);
                    }
                }
            }
            None
        }

        find_recursive(
            &self.entries,
            row,
            &mut current_row,
            0,
            self.indent,
            click_x,
        )
    }

    // =========================================================================
    // Vertical Scroll
    // =========================================================================

    /// Determines scrollbar visibility without circular dependency.
    /// Returns (needs_vertical, needs_horizontal).
    pub(super) fn scrollbar_visibility(&self) -> (bool, bool) {
        let rect = self.base.rect;
        let available_height = rect.height - self.header_height;
        let available_width = rect.width;

        // Calculate content dimensions
        let content_h = self.content_height();
        let content_w = self.raw_content_width();

        // First pass: check without any scrollbars
        let needs_vscroll_base = content_h > available_height;
        let needs_hscroll_base = content_w > available_width;

        // Second pass: if one scrollbar is needed, check if the other is needed
        let needs_vscroll = if needs_hscroll_base {
            content_h > (available_height - Self::SCROLLBAR_SIZE)
        } else {
            needs_vscroll_base
        };

        let needs_hscroll = if needs_vscroll {
            content_w > (available_width - Self::SCROLLBAR_SIZE)
        } else {
            needs_hscroll_base
        };

        (needs_vscroll, needs_hscroll)
    }

    /// Returns the visible height for content (excluding header and horizontal scrollbar).
    pub(super) fn visible_height(&self) -> f32 {
        let (_, needs_hscroll) = self.scrollbar_visibility();
        let hscroll_height = if needs_hscroll {
            Self::SCROLLBAR_SIZE
        } else {
            0.0
        };
        (self.base.rect.height - self.header_height - hscroll_height).max(0.0)
    }

    /// Returns the visible width for content (excluding vertical scrollbar).
    pub(super) fn visible_width(&self) -> f32 {
        let (needs_vscroll, _) = self.scrollbar_visibility();
        let vscroll_width = if needs_vscroll {
            Self::SCROLLBAR_SIZE
        } else {
            0.0
        };
        (self.base.rect.width - vscroll_width).max(0.0)
    }

    /// Returns the total content height based on visible rows.
    pub(super) fn content_height(&self) -> f32 {
        let row_count = if self.is_filtering() {
            self.filtered_results.len()
        } else {
            self.count_visible_rows()
        };
        row_count as f32 * self.row_height
    }

    /// Returns the maximum scroll offset.
    pub(super) fn max_scroll(&self) -> f32 {
        (self.content_height() - self.visible_height()).max(0.0)
    }

    /// Clamps the scroll offset to valid range.
    pub(super) fn clamp_scroll(&mut self) {
        self.scroll_offset = self.scroll_offset.clamp(0.0, self.max_scroll());
    }

    /// Returns whether a vertical scrollbar is needed.
    pub(super) fn needs_scrollbar(&self) -> bool {
        self.scrollbar_visibility().0
    }

    /// Returns the scrollbar track rectangle.
    pub(super) fn scrollbar_track_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(
            rect.x + rect.width - Self::SCROLLBAR_SIZE,
            rect.y + self.header_height,
            Self::SCROLLBAR_SIZE,
            self.visible_height(),
        )
    }

    /// Returns the scrollbar thumb rectangle.
    pub(super) fn scrollbar_thumb_rect(&self) -> Rect {
        let track = self.scrollbar_track_rect();
        let visible_height = self.visible_height();
        let content_height = self.content_height().max(1.0);

        // Calculate thumb size proportional to visible/content ratio
        let thumb_ratio = (visible_height / content_height).min(1.0);
        let thumb_height = (thumb_ratio * track.height).max(Self::MIN_THUMB_SIZE);

        // Calculate thumb position
        let max_scroll = self.max_scroll();
        let scroll_ratio = if max_scroll > 0.0 {
            self.scroll_offset / max_scroll
        } else {
            0.0
        };
        let thumb_travel = track.height - thumb_height;
        let thumb_y = track.y + scroll_ratio * thumb_travel;

        Rect::new(track.x, thumb_y, track.width, thumb_height)
    }

    /// Handles vertical scrollbar thumb dragging.
    pub(super) fn handle_scrollbar_drag(&mut self, mouse_y: f32) {
        let track = self.scrollbar_track_rect();
        let thumb_height = self.scrollbar_thumb_rect().height;
        let thumb_travel = track.height - thumb_height;

        if thumb_travel > 0.0 {
            let delta_y = mouse_y - self.drag_start_y;
            let scroll_per_pixel = self.max_scroll() / thumb_travel;
            self.scroll_offset = self.drag_start_scroll + delta_y * scroll_per_pixel;
            self.clamp_scroll();
        }
    }

    // =========================================================================
    // Horizontal Scroll
    // =========================================================================

    /// Returns the raw content width without considering scrollbar visibility.
    /// Used by scrollbar_visibility to avoid circular dependency.
    pub(super) fn raw_content_width(&self) -> f32 {
        use super::types::AssetEntry;

        // Estimate char width for font size 12
        let char_width = 7.0;
        let icon_space = 24.0; // icon + padding

        if self.is_filtering() {
            // For filtered view, use longest relative path
            let max_len = self
                .filtered_results
                .iter()
                .filter_map(|&idx| self.flat_assets.get(idx))
                .map(|a| a.relative_path.len())
                .max()
                .unwrap_or(20);
            icon_space + (max_len as f32 * char_width) + 20.0
        } else {
            // For tree view, calculate based on max depth and name length
            fn calc_max_width(
                entries: &[AssetEntry],
                depth: usize,
                indent: f32,
                char_width: f32,
            ) -> f32 {
                let mut max_w = 0.0f32;
                for entry in entries {
                    let indent_width = depth as f32 * indent;
                    let name_width = entry.name.len() as f32 * char_width;
                    let row_width = indent_width + 24.0 + name_width + 20.0; // icon + padding
                    max_w = max_w.max(row_width);

                    if entry.expanded && !entry.children.is_empty() {
                        let child_max =
                            calc_max_width(&entry.children, depth + 1, indent, char_width);
                        max_w = max_w.max(child_max);
                    }
                }
                max_w
            }
            calc_max_width(&self.entries, 0, self.indent, char_width).max(100.0)
        }
    }

    /// Returns the estimated content width based on actual content.
    pub(super) fn content_width(&self) -> f32 {
        self.raw_content_width()
    }

    /// Returns the maximum horizontal scroll offset.
    pub(super) fn max_hscroll(&self) -> f32 {
        (self.content_width() - self.visible_width()).max(0.0)
    }

    /// Clamps the horizontal scroll offset to valid range.
    pub(super) fn clamp_hscroll(&mut self) {
        self.scroll_offset_x = self.scroll_offset_x.clamp(0.0, self.max_hscroll());
    }

    /// Returns whether a horizontal scrollbar is needed.
    pub(super) fn needs_hscrollbar(&self) -> bool {
        self.scrollbar_visibility().1
    }

    /// Returns the horizontal scrollbar track rectangle.
    pub(super) fn hscrollbar_track_rect(&self) -> Rect {
        let rect = self.base.rect;
        let vscroll_width = if self.needs_scrollbar() {
            Self::SCROLLBAR_SIZE
        } else {
            0.0
        };
        Rect::new(
            rect.x,
            rect.y + rect.height - Self::SCROLLBAR_SIZE,
            rect.width - vscroll_width,
            Self::SCROLLBAR_SIZE,
        )
    }

    /// Returns the horizontal scrollbar thumb rectangle.
    pub(super) fn hscrollbar_thumb_rect(&self) -> Rect {
        let track = self.hscrollbar_track_rect();
        let visible_width = self.visible_width();
        let content_width = self.content_width().max(1.0);

        // Calculate thumb size proportional to visible/content ratio
        let thumb_ratio = (visible_width / content_width).min(1.0);
        let thumb_width = (thumb_ratio * track.width).max(Self::MIN_THUMB_SIZE);

        // Calculate thumb position
        let max_hscroll = self.max_hscroll();
        let scroll_ratio = if max_hscroll > 0.0 {
            self.scroll_offset_x / max_hscroll
        } else {
            0.0
        };
        let thumb_travel = track.width - thumb_width;
        let thumb_x = track.x + scroll_ratio * thumb_travel;

        Rect::new(thumb_x, track.y, thumb_width, track.height)
    }

    /// Handles horizontal scrollbar thumb dragging.
    pub(super) fn handle_hscrollbar_drag(&mut self, mouse_x: f32) {
        let track = self.hscrollbar_track_rect();
        let thumb_width = self.hscrollbar_thumb_rect().width;
        let thumb_travel = track.width - thumb_width;

        if thumb_travel > 0.0 {
            let delta_x = mouse_x - self.drag_start_x;
            let scroll_per_pixel = self.max_hscroll() / thumb_travel;
            self.scroll_offset_x = self.drag_start_hscroll + delta_x * scroll_per_pixel;
            self.clamp_hscroll();
        }
    }

    // =========================================================================
    // Search Input
    // =========================================================================

    /// Inserts a character into the search query at the cursor position.
    pub(super) fn insert_search_char(&mut self, c: char) {
        self.search_query.insert(self.search_cursor, c);
        self.search_cursor += c.len_utf8();
        self.update_filtered_results();
        self.pending_events
            .push(AssetBrowserEvent::SearchChanged(self.search_query.clone()));
    }

    /// Deletes the character before the cursor in the search query.
    pub(super) fn delete_search_char(&mut self) {
        if self.search_cursor > 0 {
            let prev_char_boundary = self.search_query[..self.search_cursor]
                .char_indices()
                .next_back()
                .map(|(i, _)| i)
                .unwrap_or(0);
            self.search_query.remove(prev_char_boundary);
            self.search_cursor = prev_char_boundary;
            self.update_filtered_results();
            self.pending_events
                .push(AssetBrowserEvent::SearchChanged(self.search_query.clone()));
        }
    }

    // =========================================================================
    // Drag State
    // =========================================================================

    /// Returns `true` if there is an active drag operation.
    pub fn is_dragging(&self) -> bool {
        self.drag_state
            .as_ref()
            .map(|s| s.drag_active)
            .unwrap_or(false)
    }

    /// Returns the current drag state, if any.
    pub fn drag_state(&self) -> Option<&AssetDragState> {
        self.drag_state.as_ref()
    }

    /// Cancels any active drag operation.
    pub fn cancel_drag(&mut self) {
        if self.drag_state.is_some() {
            self.pending_events.push(AssetBrowserEvent::DragCancelled);
        }
        self.drag_state = None;
        self.mouse_down_position = None;
        self.mouse_down_asset = None;
    }

    /// Completes a drag operation at the given position.
    /// Returns the drag state if there was an active drag.
    pub fn complete_drag(&mut self, position: Vec2) -> Option<AssetDragState> {
        if let Some(ref mut drag) = self.drag_state {
            if drag.drag_active {
                self.pending_events.push(AssetBrowserEvent::DragEnd {
                    path: drag.path.clone(),
                    asset_type: drag.asset_type,
                    position,
                });
            }
        }
        let state = self.drag_state.take();
        self.mouse_down_position = None;
        self.mouse_down_asset = None;
        state
    }

    /// Starts a drag operation if threshold is exceeded.
    pub(super) fn try_start_drag(&mut self, position: Vec2) -> bool {
        if let (Some(down_pos), Some((path, asset_type, name))) =
            (&self.mouse_down_position, &self.mouse_down_asset)
        {
            let distance = (position - *down_pos).length();

            // Start drag if threshold exceeded and not already dragging
            if distance >= DRAG_THRESHOLD && self.drag_state.is_none() {
                self.drag_state = Some(AssetDragState {
                    path: path.clone(),
                    asset_type: *asset_type,
                    name: name.clone(),
                    start_position: *down_pos,
                    current_position: position,
                    drag_active: true,
                });
                self.pending_events.push(AssetBrowserEvent::DragStart {
                    path: path.clone(),
                    asset_type: *asset_type,
                });
                return true;
            }
        }
        false
    }

    /// Updates drag position while dragging.
    pub(super) fn update_drag_position(&mut self, position: Vec2) {
        if let Some(ref mut drag) = self.drag_state {
            if drag.drag_active {
                drag.current_position = position;
                self.pending_events.push(AssetBrowserEvent::DragMove {
                    path: drag.path.clone(),
                    asset_type: drag.asset_type,
                    position,
                });
            }
        }
    }

    /// Stores mouse down position for potential drag.
    pub(super) fn set_mouse_down(
        &mut self,
        position: Vec2,
        path: PathBuf,
        asset_type: AssetType,
        name: String,
    ) {
        self.mouse_down_position = Some(position);
        self.mouse_down_asset = Some((path, asset_type, name));
    }

    /// Clears mouse down state.
    pub(super) fn clear_mouse_down(&mut self) {
        self.mouse_down_position = None;
        self.mouse_down_asset = None;
    }
}
