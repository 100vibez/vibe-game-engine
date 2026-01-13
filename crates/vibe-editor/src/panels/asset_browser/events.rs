//! Event handling for the asset browser (mouse, keyboard, drag-and-drop).

use glam::Vec2;
use vibe_ui::event::{ButtonState, EventResponse, KeyCode, MouseButton, UiEvent};
use vibe_ui::widget::EventContext;

use super::browser::AssetBrowser;
use super::types::{AssetBrowserEvent, AssetFilter};

impl AssetBrowser {
    /// Handles all UI events for the asset browser.
    pub(super) fn handle_ui_event(
        &mut self,
        _ctx: &mut EventContext,
        event: &UiEvent,
    ) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseMove { position } => self.handle_mouse_move(*position),

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => self.handle_mouse_down(*position),

            UiEvent::KeyDown { key, modifiers: _ } if self.search_focused => {
                self.handle_key_down(*key)
            }

            UiEvent::CharInput { char } if self.search_focused => self.handle_char_input(*char),

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Released,
                position,
                ..
            } => self.handle_mouse_up(*position),

            UiEvent::MouseButton {
                button: MouseButton::Right,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => self.handle_right_click(*position),

            UiEvent::MouseWheel { delta, position } => self.handle_mouse_wheel(*delta, *position),

            UiEvent::FocusLost => self.handle_focus_lost(),

            _ => EventResponse::Ignored,
        }
    }

    /// Handles mouse move events.
    fn handle_mouse_move(&mut self, position: Vec2) -> EventResponse {
        // Check for drag initiation if mouse button is held on an asset
        if self.try_start_drag(position) {
            return EventResponse::Handled;
        }

        // Update drag position while dragging
        if self.drag_state.as_ref().is_some_and(|d| d.drag_active) {
            self.update_drag_position(position);
            return EventResponse::Handled;
        }

        // Handle vertical scrollbar drag
        if self.dragging_scrollbar {
            self.handle_scrollbar_drag(position.y);
            return EventResponse::Handled;
        }

        // Handle horizontal scrollbar drag
        if self.dragging_hscrollbar {
            self.handle_hscrollbar_drag(position.x);
            return EventResponse::Handled;
        }

        let rect = self.base.rect;
        if !rect.contains(position) {
            self.hovered = None;
            self.filter_hovered = None;
            self.search_hovered = false;
            self.clear_hovered = false;
            return EventResponse::Ignored;
        }

        // Check search box hover
        self.search_hovered = self.search_box_rect().contains(position);

        // Check clear button hover
        self.clear_hovered =
            !self.search_query.is_empty() && self.clear_button_rect().contains(position);

        // Check filter button hovers
        self.filter_hovered = None;
        for i in 0..5 {
            if self.filter_button_rect(i).contains(position) {
                self.filter_hovered = Some(i);
                break;
            }
        }

        // Check content area hover
        let content_rect = self.content_rect();
        if content_rect.contains(position) {
            let local_y = position.y - content_rect.y + self.scroll_offset;
            let row = (local_y / self.row_height).floor() as usize;
            let max_rows = if self.is_filtering() {
                self.filtered_results.len()
            } else {
                self.count_visible_rows()
            };
            if row < max_rows {
                self.hovered = Some(row);
            } else {
                self.hovered = None;
            }
        } else {
            self.hovered = None;
        }

        EventResponse::Handled
    }

    /// Handles mouse button down events.
    fn handle_mouse_down(&mut self, position: Vec2) -> EventResponse {
        let rect = self.base.rect;
        if !rect.contains(position) {
            self.search_focused = false;
            return EventResponse::Ignored;
        }

        // Check if clicked on search box
        if self.search_box_rect().contains(position) {
            self.search_focused = true;
            return EventResponse::Handled;
        } else {
            self.search_focused = false;
        }

        // Check if clicked on clear button
        if !self.search_query.is_empty() && self.clear_button_rect().contains(position) {
            self.clear_search();
            return EventResponse::Handled;
        }

        // Check if clicked on a filter button
        for (i, filter) in AssetFilter::all_filters().iter().enumerate() {
            if self.filter_button_rect(i).contains(position) {
                self.set_asset_filter(*filter);
                return EventResponse::Handled;
            }
        }

        // Check if clicked on vertical scrollbar
        if self.needs_scrollbar() {
            let thumb = self.scrollbar_thumb_rect();
            if thumb.contains(position) {
                // Start scrollbar drag
                self.dragging_scrollbar = true;
                self.drag_start_y = position.y;
                self.drag_start_scroll = self.scroll_offset;
                return EventResponse::Handled;
            }

            // Check track click (page scroll)
            let track = self.scrollbar_track_rect();
            if track.contains(position) {
                let visible_height = self.visible_height();
                if position.y < thumb.y {
                    self.scroll_offset -= visible_height;
                } else {
                    self.scroll_offset += visible_height;
                }
                self.clamp_scroll();
                return EventResponse::Handled;
            }
        }

        // Check if clicked on horizontal scrollbar
        if self.needs_hscrollbar() {
            let thumb = self.hscrollbar_thumb_rect();
            if thumb.contains(position) {
                // Start horizontal scrollbar drag
                self.dragging_hscrollbar = true;
                self.drag_start_x = position.x;
                self.drag_start_hscroll = self.scroll_offset_x;
                return EventResponse::Handled;
            }

            // Check track click (page scroll)
            let track = self.hscrollbar_track_rect();
            if track.contains(position) {
                let visible_width = self.visible_width();
                if position.x < thumb.x {
                    self.scroll_offset_x -= visible_width;
                } else {
                    self.scroll_offset_x += visible_width;
                }
                self.clamp_hscroll();
                return EventResponse::Handled;
            }
        }

        // Check if clicked in content area
        let content_rect = self.content_rect();
        if !content_rect.contains(position) {
            return EventResponse::Ignored;
        }

        let local_x = position.x - content_rect.x;
        let local_y = position.y - content_rect.y + self.scroll_offset;

        if self.is_filtering() {
            self.handle_flat_list_click(position, local_y)
        } else {
            self.handle_tree_view_click(position, local_x, local_y)
        }
    }

    /// Handles click in flat filtered list.
    fn handle_flat_list_click(&mut self, position: Vec2, local_y: f32) -> EventResponse {
        let row = (local_y / self.row_height).floor() as usize;
        if row < self.filtered_results.len() {
            let asset_idx = self.filtered_results[row];
            if let Some(asset) = self.flat_assets.get(asset_idx) {
                let path = asset.path.clone();
                let asset_type = asset.asset_type;
                let name = asset.name.clone();
                let id = asset.id;

                // Check for double-click
                let is_double_click = self.last_click_id == Some(id)
                    && self.current_time.saturating_sub(self.last_click_time)
                        < self.double_click_threshold;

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

                    // Track for potential drag (only for actual assets, not folders)
                    if asset_type.is_asset() {
                        self.set_mouse_down(position, path, asset_type, name);
                    }
                }

                return EventResponse::Handled;
            }
        }
        EventResponse::Ignored
    }

    /// Handles click in tree view.
    fn handle_tree_view_click(
        &mut self,
        position: Vec2,
        local_x: f32,
        local_y: f32,
    ) -> EventResponse {
        if let Some((id, _depth, is_folder, is_on_arrow)) = self.entry_at_y(local_y, local_x) {
            // Handle arrow click for folder expand/collapse
            if is_folder && is_on_arrow {
                self.toggle_folder(id);
                return EventResponse::Handled;
            }

            // Get entry info before modifying state
            let (path, asset_type, name) = if let Some(entry) = self.find_entry_by_id(id) {
                (entry.path.clone(), entry.asset_type, entry.name.clone())
            } else {
                return EventResponse::Ignored;
            };

            // Check for double-click
            let is_double_click = self.last_click_id == Some(id)
                && self.current_time.saturating_sub(self.last_click_time)
                    < self.double_click_threshold;

            if is_double_click {
                // Double-click: open the asset or expand folder
                if is_folder {
                    self.toggle_folder(id);
                } else {
                    self.pending_events
                        .push(AssetBrowserEvent::Opened(path.clone(), asset_type));
                }
                self.last_click_id = None;
                self.last_click_time = 0;
            } else {
                // Single click: select the asset
                self.selected = Some(path.clone());
                self.pending_events
                    .push(AssetBrowserEvent::Selected(path.clone(), asset_type));
                self.last_click_id = Some(id);
                self.last_click_time = self.current_time;

                // Track for potential drag (only for actual assets, not folders)
                if asset_type.is_asset() {
                    self.set_mouse_down(position, path, asset_type, name);
                }
            }

            return EventResponse::Handled;
        }
        EventResponse::Ignored
    }

    /// Handles key down events when search is focused.
    fn handle_key_down(&mut self, key: KeyCode) -> EventResponse {
        match key {
            KeyCode::Backspace => {
                self.delete_search_char();
                EventResponse::Handled
            }
            KeyCode::Escape => {
                self.search_focused = false;
                if !self.search_query.is_empty() {
                    self.clear_search();
                }
                EventResponse::Handled
            }
            KeyCode::Enter => {
                self.search_focused = false;
                EventResponse::Handled
            }
            _ => EventResponse::Ignored,
        }
    }

    /// Handles character input when search is focused.
    fn handle_char_input(&mut self, char: char) -> EventResponse {
        if !char.is_control() {
            self.insert_search_char(char);
            EventResponse::Handled
        } else {
            EventResponse::Ignored
        }
    }

    /// Handles mouse button up events.
    fn handle_mouse_up(&mut self, position: Vec2) -> EventResponse {
        // Handle vertical scrollbar release
        if self.dragging_scrollbar {
            self.dragging_scrollbar = false;
            return EventResponse::Handled;
        }

        // Handle horizontal scrollbar release
        if self.dragging_hscrollbar {
            self.dragging_hscrollbar = false;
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
        self.clear_mouse_down();

        EventResponse::Handled
    }

    /// Handles mouse wheel events.
    fn handle_mouse_wheel(&mut self, delta: Vec2, position: Vec2) -> EventResponse {
        let rect = self.base.rect;
        if !rect.contains(position) {
            return EventResponse::Ignored;
        }

        // Only scroll in content area or scrollbar tracks
        let content_rect = self.content_rect();
        let vscrollbar_area = if self.needs_scrollbar() {
            Some(self.scrollbar_track_rect())
        } else {
            None
        };
        let hscrollbar_area = if self.needs_hscrollbar() {
            Some(self.hscrollbar_track_rect())
        } else {
            None
        };

        let in_scroll_area = content_rect.contains(position)
            || vscrollbar_area.is_some_and(|r| r.contains(position))
            || hscrollbar_area.is_some_and(|r| r.contains(position));

        if in_scroll_area {
            // Vertical scroll
            if delta.y.abs() > 0.01 {
                self.scroll_offset -= delta.y * Self::SCROLL_SPEED;
                self.clamp_scroll();
            }
            // Horizontal scroll (shift+scroll or trackpad horizontal)
            if delta.x.abs() > 0.01 {
                self.scroll_offset_x -= delta.x * Self::SCROLL_SPEED;
                self.clamp_hscroll();
            }
            return EventResponse::Handled;
        }

        EventResponse::Ignored
    }

    /// Handles focus lost events.
    fn handle_focus_lost(&mut self) -> EventResponse {
        self.hovered = None;
        self.filter_hovered = None;
        self.search_hovered = false;
        self.clear_hovered = false;
        self.search_focused = false;
        self.dragging_scrollbar = false;
        self.dragging_hscrollbar = false;
        self.cancel_drag();
        EventResponse::Handled
    }

    /// Handles right-click events for context menu.
    fn handle_right_click(&mut self, position: Vec2) -> EventResponse {
        let rect = self.base.rect;
        if !rect.contains(position) {
            return EventResponse::Ignored;
        }

        // Check if right-clicked in content area
        let content_rect = self.content_rect();
        if !content_rect.contains(position) {
            return EventResponse::Ignored;
        }

        let local_x = position.x - content_rect.x;
        let local_y = position.y - content_rect.y + self.scroll_offset;

        if self.is_filtering() {
            // Flat list mode
            let row = (local_y / self.row_height).floor() as usize;
            if row < self.filtered_results.len() {
                let asset_idx = self.filtered_results[row];
                if let Some(asset) = self.flat_assets.get(asset_idx) {
                    // Only show context menu for actual assets, not folders
                    if asset.asset_type.is_asset() {
                        self.pending_events.push(AssetBrowserEvent::ContextMenu {
                            path: asset.path.clone(),
                            asset_type: asset.asset_type,
                            position,
                        });
                        return EventResponse::Handled;
                    }
                }
            }
        } else {
            // Tree view mode
            if let Some((id, _depth, is_folder, _is_on_arrow)) = self.entry_at_y(local_y, local_x) {
                // Get entry info
                if let Some(entry) = self.find_entry_by_id(id) {
                    // Only show context menu for actual assets, not folders
                    if !is_folder && entry.asset_type.is_asset() {
                        self.pending_events.push(AssetBrowserEvent::ContextMenu {
                            path: entry.path.clone(),
                            asset_type: entry.asset_type,
                            position,
                        });
                        return EventResponse::Handled;
                    }
                }
            }
        }

        EventResponse::Ignored
    }
}
