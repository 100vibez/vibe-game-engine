//! Event handling for the AssetBrowser widget.
//!
//! Contains mouse and keyboard event processing, including:
//! - Mouse movement and hover detection
//! - Click handling (single and double-click)
//! - Drag-and-drop initiation
//! - Scrollbar interaction
//! - Keyboard input for search

use glam::Vec2;

use vibe_ui::event::EventResponse;

use super::browser::AssetBrowser;
use super::grid_view::{self, HEADER_HEIGHT};
use super::interaction::{
    entry_at_y, handle_hscrollbar_drag, handle_vscrollbar_drag, hscrollbar_thumb_rect,
    hscrollbar_track_rect, vscrollbar_thumb_rect, vscrollbar_track_rect, DRAG_THRESHOLD,
    SCROLL_SPEED,
};
use super::model::{count_visible_rows, find_entry_by_id};
use super::types::{AssetBrowserEvent, AssetDragState, AssetFilter};

impl AssetBrowser {
    pub(super) fn handle_mouse_move(&mut self, position: Vec2) -> EventResponse {
        // Check for drag initiation
        if let (Some(down_pos), Some((path, asset_type, name))) =
            (&self.mouse_down_position, &self.mouse_down_asset)
        {
            let distance = (position - *down_pos).length();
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
            }
        }

        // Update drag position
        if let Some(ref mut drag) = self.drag_state {
            if drag.drag_active {
                drag.current_position = position;
                self.pending_events.push(AssetBrowserEvent::DragMove {
                    path: drag.path.clone(),
                    asset_type: drag.asset_type,
                    position,
                });
                return EventResponse::Handled;
            }
        }

        // Handle vertical scrollbar drag
        if self.scroll_state.dragging_vscrollbar {
            let content_height = self.content_height();
            let visible_height = self.visible_height();
            let track = vscrollbar_track_rect(self.base.rect, HEADER_HEIGHT, visible_height);
            let thumb = vscrollbar_thumb_rect(
                track,
                self.scroll_state.offset_y,
                content_height,
                visible_height,
            );
            handle_vscrollbar_drag(
                &mut self.scroll_state,
                position.y,
                track,
                thumb.height,
                content_height,
                visible_height,
            );
            return EventResponse::Handled;
        }

        // Handle horizontal scrollbar drag
        if self.scroll_state.dragging_hscrollbar {
            let content_width = self.content_width();
            let visible_width = self.visible_width();
            let (needs_vscroll, _) = self.scrollbar_visibility();
            let track = hscrollbar_track_rect(self.base.rect, needs_vscroll);
            let thumb = hscrollbar_thumb_rect(
                track,
                self.scroll_state.offset_x,
                content_width,
                visible_width,
            );
            handle_hscrollbar_drag(
                &mut self.scroll_state,
                position.x,
                track,
                thumb.width,
                content_width,
                visible_width,
            );
            return EventResponse::Handled;
        }

        let rect = self.base.rect;
        if !rect.contains(position) {
            self.hover_state.clear();
            return EventResponse::Ignored;
        }

        // Check search box hover
        self.hover_state.search_box = grid_view::search_box_rect(rect).contains(position);

        // Check clear button hover
        self.hover_state.clear_button = !self.search_state.query.is_empty()
            && grid_view::clear_button_rect(rect).contains(position);

        // Check filter button hovers
        self.hover_state.filter_button = None;
        for i in 0..5 {
            if grid_view::filter_button_rect(rect, i).contains(position) {
                self.hover_state.filter_button = Some(i);
                break;
            }
        }

        // Check content area hover
        let content_rect = self.content_rect();
        if content_rect.contains(position) {
            let local_y = position.y - content_rect.y + self.scroll_state.offset_y;
            let row = (local_y / self.row_height).floor() as usize;
            let max_rows = if self.is_filtering() {
                self.filtered_results.len()
            } else {
                count_visible_rows(&self.entries)
            };
            if row < max_rows {
                self.hover_state.row = Some(row);
            } else {
                self.hover_state.row = None;
            }
        } else {
            self.hover_state.row = None;
        }

        EventResponse::Handled
    }

    pub(super) fn handle_mouse_down(&mut self, position: Vec2) -> EventResponse {
        let rect = self.base.rect;
        if !rect.contains(position) {
            self.search_state.focused = false;
            return EventResponse::Ignored;
        }

        // Check search box click
        if grid_view::search_box_rect(rect).contains(position) {
            self.search_state.focused = true;
            return EventResponse::Handled;
        }
        self.search_state.focused = false;

        // Check clear button click
        if !self.search_state.query.is_empty()
            && grid_view::clear_button_rect(rect).contains(position)
        {
            self.clear_search();
            return EventResponse::Handled;
        }

        // Check filter button click
        for (i, filter) in AssetFilter::all_filters().iter().enumerate() {
            if grid_view::filter_button_rect(rect, i).contains(position) {
                self.set_asset_filter(*filter);
                return EventResponse::Handled;
            }
        }

        // Check vertical scrollbar
        let (needs_vscroll, needs_hscroll) = self.scrollbar_visibility();
        if needs_vscroll {
            let track = vscrollbar_track_rect(rect, HEADER_HEIGHT, self.visible_height());
            let thumb = vscrollbar_thumb_rect(
                track,
                self.scroll_state.offset_y,
                self.content_height(),
                self.visible_height(),
            );
            if thumb.contains(position) {
                self.scroll_state.start_vertical_drag(position.y);
                return EventResponse::Handled;
            }
            if track.contains(position) {
                let visible_height = self.visible_height();
                if position.y < thumb.y {
                    self.scroll_state.offset_y -= visible_height;
                } else {
                    self.scroll_state.offset_y += visible_height;
                }
                self.clamp_scroll();
                return EventResponse::Handled;
            }
        }

        // Check horizontal scrollbar
        if needs_hscroll {
            let track = hscrollbar_track_rect(rect, needs_vscroll);
            let thumb = hscrollbar_thumb_rect(
                track,
                self.scroll_state.offset_x,
                self.content_width(),
                self.visible_width(),
            );
            if thumb.contains(position) {
                self.scroll_state.start_horizontal_drag(position.x);
                return EventResponse::Handled;
            }
            if track.contains(position) {
                let visible_width = self.visible_width();
                if position.x < thumb.x {
                    self.scroll_state.offset_x -= visible_width;
                } else {
                    self.scroll_state.offset_x += visible_width;
                }
                self.clamp_scroll();
                return EventResponse::Handled;
            }
        }

        // Check content area click
        let content_rect = self.content_rect();
        if !content_rect.contains(position) {
            return EventResponse::Ignored;
        }

        let local_x = position.x - content_rect.x;
        let local_y = position.y - content_rect.y + self.scroll_state.offset_y;

        if self.is_filtering() {
            self.handle_filtered_click(position, local_y)
        } else {
            self.handle_tree_click(position, local_x, local_y)
        }
    }

    pub(super) fn handle_filtered_click(&mut self, position: Vec2, local_y: f32) -> EventResponse {
        let row = (local_y / self.row_height).floor() as usize;
        if row >= self.filtered_results.len() {
            return EventResponse::Ignored;
        }

        let asset_idx = self.filtered_results[row];
        let Some(asset) = self.flat_assets.get(asset_idx) else {
            return EventResponse::Ignored;
        };

        let path = asset.path.clone();
        let asset_type = asset.asset_type;
        let name = asset.name.clone();
        let id = asset.id;

        // Check for double-click
        let is_double_click = self.last_click_id == Some(id)
            && self.current_time.saturating_sub(self.last_click_time) < self.double_click_threshold;

        if is_double_click {
            self.pending_events
                .push(AssetBrowserEvent::Opened(path.clone(), asset_type));
            self.last_click_id = None;
            self.last_click_time = 0;
        } else {
            self.selected = Some(path.clone());
            self.pending_events
                .push(AssetBrowserEvent::Selected(path.clone(), asset_type));
            self.last_click_id = Some(id);
            self.last_click_time = self.current_time;

            if asset_type.is_asset() {
                self.mouse_down_position = Some(position);
                self.mouse_down_asset = Some((path, asset_type, name));
            }
        }

        EventResponse::Handled
    }

    pub(super) fn handle_tree_click(
        &mut self,
        position: Vec2,
        local_x: f32,
        local_y: f32,
    ) -> EventResponse {
        let Some((id, _depth, is_folder, is_on_arrow)) = entry_at_y(
            &self.entries,
            local_y,
            local_x,
            self.row_height,
            self.indent,
        ) else {
            return EventResponse::Ignored;
        };

        // Handle arrow click for folder expand/collapse
        if is_folder && is_on_arrow {
            self.toggle_folder(id);
            return EventResponse::Handled;
        }

        // Get entry info
        let Some(entry) = find_entry_by_id(&self.entries, id) else {
            return EventResponse::Ignored;
        };

        let path = entry.path.clone();
        let asset_type = entry.asset_type;
        let name = entry.name.clone();

        // Check for double-click
        let is_double_click = self.last_click_id == Some(id)
            && self.current_time.saturating_sub(self.last_click_time) < self.double_click_threshold;

        if is_double_click {
            if is_folder {
                self.toggle_folder(id);
            } else {
                self.pending_events
                    .push(AssetBrowserEvent::Opened(path.clone(), asset_type));
            }
            self.last_click_id = None;
            self.last_click_time = 0;
        } else {
            self.selected = Some(path.clone());
            self.pending_events
                .push(AssetBrowserEvent::Selected(path.clone(), asset_type));
            self.last_click_id = Some(id);
            self.last_click_time = self.current_time;

            if asset_type.is_asset() {
                self.mouse_down_position = Some(position);
                self.mouse_down_asset = Some((path, asset_type, name));
            }
        }

        EventResponse::Handled
    }

    pub(super) fn handle_mouse_up(&mut self, position: Vec2) -> EventResponse {
        // Handle scrollbar release
        if self.scroll_state.is_dragging() {
            self.scroll_state.end_drag();
            return EventResponse::Handled;
        }

        // Handle drag completion
        if let Some(ref drag) = self.drag_state {
            if drag.drag_active {
                self.pending_events.push(AssetBrowserEvent::DragEnd {
                    path: drag.path.clone(),
                    asset_type: drag.asset_type,
                    position,
                });
            }
        }

        // Clear drag state
        self.drag_state = None;
        self.mouse_down_position = None;
        self.mouse_down_asset = None;

        EventResponse::Handled
    }

    pub(super) fn handle_mouse_wheel(&mut self, delta: Vec2, position: Vec2) -> EventResponse {
        let rect = self.base.rect;
        if !rect.contains(position) {
            return EventResponse::Ignored;
        }

        let content_rect = self.content_rect();
        let (needs_vscroll, needs_hscroll) = self.scrollbar_visibility();

        let vscrollbar_area = if needs_vscroll {
            Some(vscrollbar_track_rect(
                rect,
                HEADER_HEIGHT,
                self.visible_height(),
            ))
        } else {
            None
        };
        let hscrollbar_area = if needs_hscroll {
            Some(hscrollbar_track_rect(rect, needs_vscroll))
        } else {
            None
        };

        let in_scroll_area = content_rect.contains(position)
            || vscrollbar_area.is_some_and(|r| r.contains(position))
            || hscrollbar_area.is_some_and(|r| r.contains(position));

        if in_scroll_area {
            if delta.y.abs() > 0.01 {
                self.scroll_state.offset_y -= delta.y * SCROLL_SPEED;
            }
            if delta.x.abs() > 0.01 {
                self.scroll_state.offset_x -= delta.x * SCROLL_SPEED;
            }
            self.clamp_scroll();
            return EventResponse::Handled;
        }

        EventResponse::Ignored
    }
}
