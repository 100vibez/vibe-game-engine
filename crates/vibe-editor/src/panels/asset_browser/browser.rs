//! Asset browser widget implementation.
//!
//! Contains the main `AssetBrowser` struct and its Widget implementation.
//! This module composes functionality from:
//! - `model` - Filesystem scanning, filtering, search
//! - `interaction` - Scroll state, hit testing
//! - `tree_view` - Directory tree rendering
//! - `grid_view` - Flat list rendering, header drawing

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use glam::Vec2;

use vibe_ui::draw::DrawContext;
use vibe_ui::event::{ButtonState, EventResponse, KeyCode, MouseButton, UiEvent};
use vibe_ui::layout::LayoutStyle;
use vibe_ui::theme::Color;
use vibe_ui::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};
use vibe_ui::widgets::tree::TreeNode;

use super::grid_view::{
    draw_flat_view, draw_header, draw_scrollbars, FlatViewParams, HeaderParams, ScrollbarParams,
    HEADER_HEIGHT,
};
use super::interaction::{
    hscrollbar_thumb_rect, hscrollbar_track_rect, scrollbar_visibility, vscrollbar_thumb_rect,
    vscrollbar_track_rect, HoverState, ScrollState, SearchState, SCROLLBAR_SIZE,
};
use super::model::{
    build_flat_assets, calculate_filtered_content_width, calculate_tree_content_width,
    collapse_all, count_visible_rows, expand_all, filter_assets, find_entry_by_id_mut,
    find_match_ranges, scan_directory, sort_entries,
};
use super::tree_view::{draw_tree_view, TreeViewParams};
use super::types::{
    AssetBrowserEvent, AssetDragState, AssetEntry, AssetFilter, AssetType, FlatAssetEntry,
};

/// Asset Browser panel widget.
///
/// Displays project assets in a file/folder tree with search and filtering.
pub struct AssetBrowser {
    pub(super) base: WidgetBase,
    /// Root directory to scan for assets.
    root_path: PathBuf,
    /// Current path being displayed (for navigation).
    current_path: PathBuf,
    /// All asset entries.
    pub(super) entries: Vec<AssetEntry>,
    /// Mapping from node ID to asset entry path.
    node_to_path: HashMap<u64, PathBuf>,
    /// Counter for generating unique node IDs.
    next_id: u64,
    /// Currently selected asset path.
    pub(super) selected: Option<PathBuf>,
    /// Pending events to be consumed.
    pub(super) pending_events: Vec<AssetBrowserEvent>,
    /// Active asset type filter.
    active_filter: AssetFilter,
    /// Cached flat list of all assets (non-folders) for filtering.
    pub(super) flat_assets: Vec<FlatAssetEntry>,
    /// Cached filtered results (indices into `flat_assets`).
    pub(super) filtered_results: Vec<usize>,
    /// Search state (query, cursor, focus).
    pub(super) search_state: SearchState,
    /// Hover state for UI elements.
    pub(super) hover_state: HoverState,
    /// Scroll state (offsets, drag state).
    pub(super) scroll_state: ScrollState,
    /// Row height in pixels.
    pub row_height: f32,
    /// Indentation per level in pixels.
    pub indent: f32,
    /// Whether to show hidden files.
    pub show_hidden: bool,
    /// Last click time for double-click detection (in milliseconds).
    pub(super) last_click_time: u64,
    /// Last clicked item ID for double-click detection.
    pub(super) last_click_id: Option<u64>,
    /// Time threshold for double-click in milliseconds.
    pub(super) double_click_threshold: u64,
    /// Custom text color.
    pub text_color: Option<Color>,
    /// Custom selection color.
    pub selection_color: Option<Color>,
    /// Custom hover color.
    pub hover_color: Option<Color>,
    /// Current timestamp for double-click detection.
    pub(super) current_time: u64,
    /// Active drag state (if any).
    pub(super) drag_state: Option<AssetDragState>,
    /// Mouse button state tracking - position where mouse was pressed.
    pub(super) mouse_down_position: Option<Vec2>,
    /// Asset where mouse was pressed (path, type, name).
    pub(super) mouse_down_asset: Option<(PathBuf, AssetType, String)>,
    /// Whether to show thumbnails for image assets.
    show_thumbnails: bool,
    /// Cached thumbnail pixel data for image assets (RGBA, 32x32 or 48x48).
    thumbnail_data: HashMap<PathBuf, (u32, u32, Vec<u8>)>,
}

impl AssetBrowser {
    /// Creates a new asset browser with the given root path.
    pub fn new(root_path: impl Into<PathBuf>) -> Self {
        let root_path = root_path.into();
        let current_path = root_path.clone();

        let mut browser = Self {
            base: WidgetBase::new("AssetBrowser").with_focusable(true),
            root_path,
            current_path,
            entries: Vec::new(),
            node_to_path: HashMap::new(),
            next_id: 1,
            selected: None,
            pending_events: Vec::new(),
            active_filter: AssetFilter::All,
            flat_assets: Vec::new(),
            filtered_results: Vec::new(),
            search_state: SearchState::new(),
            hover_state: HoverState::new(),
            scroll_state: ScrollState::new(),
            row_height: 22.0,
            indent: 16.0,
            show_hidden: false,
            last_click_time: 0,
            last_click_id: None,
            double_click_threshold: 400,
            text_color: None,
            selection_color: None,
            hover_color: None,
            current_time: 0,
            drag_state: None,
            mouse_down_position: None,
            mouse_down_asset: None,
            show_thumbnails: true,
            thumbnail_data: HashMap::new(),
        };

        // Initial scan
        browser.refresh();
        browser
    }

    /// Sets the layout style.
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Sets the row height.
    pub fn with_row_height(mut self, height: f32) -> Self {
        self.row_height = height;
        self
    }

    /// Sets the indentation.
    pub fn with_indent(mut self, indent: f32) -> Self {
        self.indent = indent;
        self
    }

    /// Sets the text color.
    pub fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Sets the selection color.
    pub fn with_selection_color(mut self, color: Color) -> Self {
        self.selection_color = Some(color);
        self
    }

    /// Sets the hover color.
    pub fn with_hover_color(mut self, color: Color) -> Self {
        self.hover_color = Some(color);
        self
    }

    /// Sets whether to show hidden files.
    pub fn with_show_hidden(mut self, show: bool) -> Self {
        self.show_hidden = show;
        self
    }

    /// Sets whether to show thumbnails for image assets.
    pub fn with_show_thumbnails(mut self, show: bool) -> Self {
        self.show_thumbnails = show;
        self
    }

    /// Returns whether thumbnails are enabled for display.
    pub fn show_thumbnails(&self) -> bool {
        self.show_thumbnails
    }

    /// Sets whether to show thumbnails for image assets.
    pub fn set_show_thumbnails(&mut self, show: bool) {
        self.show_thumbnails = show;
    }

    /// Sets thumbnail data for a specific asset path.
    pub fn set_thumbnail(&mut self, path: PathBuf, width: u32, height: u32, data: Vec<u8>) {
        self.thumbnail_data.insert(path, (width, height, data));
    }

    /// Gets thumbnail data for a specific asset path, if available.
    pub fn get_thumbnail(&self, path: &Path) -> Option<&(u32, u32, Vec<u8>)> {
        self.thumbnail_data.get(path)
    }

    /// Checks if thumbnail data exists for a path.
    pub fn has_thumbnail(&self, path: &Path) -> bool {
        self.thumbnail_data.contains_key(path)
    }

    /// Clears all cached thumbnail data.
    pub fn clear_thumbnails(&mut self) {
        self.thumbnail_data.clear();
    }

    /// Returns paths of image assets that need thumbnails.
    pub fn get_image_paths_needing_thumbnails(&self) -> Vec<PathBuf> {
        self.flat_assets
            .iter()
            .filter(|asset| {
                matches!(asset.asset_type, AssetType::Png | AssetType::Jpg)
                    && !self.thumbnail_data.contains_key(&asset.path)
            })
            .map(|asset| asset.path.clone())
            .collect()
    }

    /// Returns the currently selected asset path.
    pub fn selected(&self) -> Option<&PathBuf> {
        self.selected.as_ref()
    }

    /// Sets the selected asset path.
    pub fn set_selected(&mut self, path: Option<PathBuf>) {
        self.selected = path;
    }

    /// Returns the current search query.
    pub fn search_query(&self) -> &str {
        &self.search_state.query
    }

    /// Sets the search query and updates filtered results.
    pub fn set_search(&mut self, query: impl Into<String>) {
        let query = query.into();
        if self.search_state.query != query {
            self.search_state.set_query(query.clone());
            self.update_filtered_results();
            self.pending_events
                .push(AssetBrowserEvent::SearchChanged(query));
        }
    }

    /// Clears the search query.
    pub fn clear_search(&mut self) {
        if !self.search_state.query.is_empty() {
            self.search_state.clear();
            self.update_filtered_results();
            self.pending_events
                .push(AssetBrowserEvent::SearchChanged(String::new()));
        }
    }

    /// Returns the current filter query (deprecated, use `search_query`).
    #[deprecated(note = "Use search_query() instead")]
    pub fn filter_query(&self) -> &str {
        &self.search_state.query
    }

    /// Sets the filter query (deprecated, use `set_search`).
    #[deprecated(note = "Use set_search() instead")]
    pub fn set_filter(&mut self, query: impl Into<String>) {
        self.set_search(query);
    }

    /// Clears the filter query (deprecated, use `clear_search`).
    #[deprecated(note = "Use clear_search() instead")]
    pub fn clear_filter(&mut self) {
        self.clear_search();
    }

    /// Returns the active asset type filter.
    pub fn active_filter(&self) -> AssetFilter {
        self.active_filter
    }

    /// Sets the active asset type filter.
    pub fn set_asset_filter(&mut self, filter: AssetFilter) {
        if self.active_filter != filter {
            self.active_filter = filter;
            self.update_filtered_results();
            self.pending_events
                .push(AssetBrowserEvent::FilterChanged(filter));
        }
    }

    /// Returns true if we are in search/filter mode (showing flat results).
    pub fn is_filtering(&self) -> bool {
        !self.search_state.query.is_empty() || self.active_filter != AssetFilter::All
    }

    /// Updates the filtered results based on search query and active filter.
    fn update_filtered_results(&mut self) {
        self.filtered_results = filter_assets(
            &self.flat_assets,
            &self.search_state.query,
            self.active_filter,
        );

        log::debug!(
            "Asset browser filter updated: {} results (query='{}', filter={:?})",
            self.filtered_results.len(),
            self.search_state.query,
            self.active_filter
        );
    }

    /// Returns filtered assets for display.
    pub fn filtered_assets(&self) -> Vec<&FlatAssetEntry> {
        self.filtered_results
            .iter()
            .filter_map(|&idx| self.flat_assets.get(idx))
            .collect()
    }

    /// Drains and returns pending events.
    pub fn take_events(&mut self) -> Vec<AssetBrowserEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// Returns true if there are pending events.
    pub fn has_events(&self) -> bool {
        !self.pending_events.is_empty()
    }

    /// Gets the root path.
    pub fn root_path(&self) -> &Path {
        &self.root_path
    }

    /// Sets a new root path and refreshes.
    pub fn set_root_path(&mut self, path: impl Into<PathBuf>) {
        self.root_path = path.into();
        self.current_path = self.root_path.clone();
        self.refresh();
    }

    /// Refreshes the asset list by re-scanning the directory.
    pub fn refresh(&mut self) {
        self.entries.clear();
        self.node_to_path.clear();
        self.flat_assets.clear();
        self.next_id = 1;

        if self.root_path.exists() && self.root_path.is_dir() {
            self.entries = scan_directory(
                &self.root_path,
                self.show_hidden,
                &mut self.next_id,
                &mut self.node_to_path,
                0,
            );
        }

        // Sort entries: folders first, then alphabetically
        sort_entries(&mut self.entries);

        // Build flat asset list for filtering
        self.flat_assets = build_flat_assets(&self.entries, &self.root_path);

        // Update filtered results
        self.update_filtered_results();

        log::debug!(
            "Asset browser refreshed: {} entries, {} assets from {:?}",
            self.entries.len(),
            self.flat_assets.len(),
            self.root_path
        );
    }

    /// Toggles the expanded state of a folder.
    pub fn toggle_folder(&mut self, id: u64) {
        if let Some(entry) = find_entry_by_id_mut(&mut self.entries, id) {
            if entry.is_folder() {
                entry.expanded = !entry.expanded;
                let path = entry.path.clone();
                if entry.expanded {
                    self.pending_events
                        .push(AssetBrowserEvent::FolderExpanded(path));
                } else {
                    self.pending_events
                        .push(AssetBrowserEvent::FolderCollapsed(path));
                }
            }
        }
    }

    /// Expands a folder by ID.
    pub fn expand_folder(&mut self, id: u64) {
        let path = if let Some(entry) = find_entry_by_id_mut(&mut self.entries, id) {
            if entry.is_folder() && !entry.expanded {
                entry.expanded = true;
                Some(entry.path.clone())
            } else {
                None
            }
        } else {
            None
        };
        if let Some(path) = path {
            self.pending_events
                .push(AssetBrowserEvent::FolderExpanded(path));
        }
    }

    /// Collapses a folder by ID.
    pub fn collapse_folder(&mut self, id: u64) {
        let path = if let Some(entry) = find_entry_by_id_mut(&mut self.entries, id) {
            if entry.is_folder() && entry.expanded {
                entry.expanded = false;
                Some(entry.path.clone())
            } else {
                None
            }
        } else {
            None
        };
        if let Some(path) = path {
            self.pending_events
                .push(AssetBrowserEvent::FolderCollapsed(path));
        }
    }

    /// Expands all folders.
    pub fn expand_all(&mut self) {
        expand_all(&mut self.entries);
    }

    /// Collapses all folders.
    pub fn collapse_all(&mut self) {
        collapse_all(&mut self.entries);
    }

    /// Converts entries to tree nodes for display.
    pub fn to_tree_nodes(&self) -> Vec<TreeNode> {
        self.entries
            .iter()
            .map(super::types::AssetEntry::to_tree_node)
            .collect()
    }

    /// Updates the current time (call this each frame for double-click detection).
    pub fn update_time(&mut self, current_time_ms: u64) {
        self.current_time = current_time_ms;
    }

    /// Returns `true` if there is an active drag operation.
    pub fn is_dragging(&self) -> bool {
        self.drag_state.as_ref().is_some_and(|s| s.drag_active)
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

    // =========================================================================
    // Internal Layout Helpers
    // =========================================================================

    /// Returns the content height based on visible rows.
    pub(super) fn content_height(&self) -> f32 {
        let row_count = if self.is_filtering() {
            self.filtered_results.len()
        } else {
            count_visible_rows(&self.entries)
        };
        row_count as f32 * self.row_height
    }

    /// Returns the content width.
    pub(super) fn content_width(&self) -> f32 {
        if self.is_filtering() {
            calculate_filtered_content_width(&self.filtered_results, &self.flat_assets)
        } else {
            calculate_tree_content_width(&self.entries, self.indent)
        }
    }

    /// Returns scrollbar visibility (needs_vertical, needs_horizontal).
    pub(super) fn scrollbar_visibility(&self) -> (bool, bool) {
        let rect = self.base.rect;
        let available_height = rect.height - HEADER_HEIGHT;
        let available_width = rect.width;
        scrollbar_visibility(
            self.content_height(),
            self.content_width(),
            available_height,
            available_width,
        )
    }

    /// Returns the visible height for content.
    pub(super) fn visible_height(&self) -> f32 {
        let (_, needs_hscroll) = self.scrollbar_visibility();
        let hscroll_height = if needs_hscroll { SCROLLBAR_SIZE } else { 0.0 };
        (self.base.rect.height - HEADER_HEIGHT - hscroll_height).max(0.0)
    }

    /// Returns the visible width for content.
    pub(super) fn visible_width(&self) -> f32 {
        let (needs_vscroll, _) = self.scrollbar_visibility();
        let vscroll_width = if needs_vscroll { SCROLLBAR_SIZE } else { 0.0 };
        (self.base.rect.width - vscroll_width).max(0.0)
    }

    /// Returns the content area rectangle.
    pub(super) fn content_rect(&self) -> Rect {
        let rect = self.base.rect;
        let (needs_vscroll, needs_hscroll) = self.scrollbar_visibility();
        let vscroll_width = if needs_vscroll { SCROLLBAR_SIZE } else { 0.0 };
        let hscroll_height = if needs_hscroll { SCROLLBAR_SIZE } else { 0.0 };
        Rect::new(
            rect.x,
            rect.y + HEADER_HEIGHT,
            rect.width - vscroll_width,
            rect.height - HEADER_HEIGHT - hscroll_height,
        )
    }

    /// Clamps scroll offsets to valid ranges.
    pub(super) fn clamp_scroll(&mut self) {
        self.scroll_state
            .clamp_vertical(self.content_height(), self.visible_height());
        self.scroll_state
            .clamp_horizontal(self.content_width(), self.visible_width());
    }

    /// Finds matching ranges in text for highlighting (public for testing).
    pub fn find_match_ranges(text: &str, query: &str) -> Vec<(usize, usize)> {
        find_match_ranges(text, query)
    }
}

impl Default for AssetBrowser {
    fn default() -> Self {
        Self::new("assets")
    }
}

impl Widget for AssetBrowser {
    fn handle(&self) -> vibe_ui::WidgetHandle {
        self.base.handle
    }

    fn base(&self) -> &WidgetBase {
        &self.base
    }

    fn base_mut(&mut self) -> &mut WidgetBase {
        &mut self.base
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn measure(&self, _ctx: &MeasureContext) -> Size {
        let visible_rows = if self.is_filtering() {
            self.filtered_results.len()
        } else {
            count_visible_rows(&self.entries)
        };
        let content_height = visible_rows as f32 * self.row_height;
        Size::new(250.0, HEADER_HEIGHT + content_height)
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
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

            UiEvent::KeyDown { key, modifiers: _ } if self.search_state.focused => match key {
                KeyCode::Backspace => {
                    self.search_state.delete_char();
                    self.update_filtered_results();
                    self.pending_events.push(AssetBrowserEvent::SearchChanged(
                        self.search_state.query.clone(),
                    ));
                    EventResponse::Handled
                }
                KeyCode::Escape => {
                    self.search_state.focused = false;
                    if !self.search_state.query.is_empty() {
                        self.clear_search();
                    }
                    EventResponse::Handled
                }
                KeyCode::Enter => {
                    self.search_state.focused = false;
                    EventResponse::Handled
                }
                _ => EventResponse::Ignored,
            },

            UiEvent::CharInput { char } if self.search_state.focused => {
                if char.is_control() {
                    EventResponse::Ignored
                } else {
                    self.search_state.insert_char(*char);
                    self.update_filtered_results();
                    self.pending_events.push(AssetBrowserEvent::SearchChanged(
                        self.search_state.query.clone(),
                    ));
                    EventResponse::Handled
                }
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Released,
                position,
                ..
            } => self.handle_mouse_up(*position),

            UiEvent::MouseWheel { delta, position } => self.handle_mouse_wheel(*delta, *position),

            UiEvent::FocusLost => {
                self.hover_state.clear();
                self.search_state.focused = false;
                self.scroll_state.end_drag();
                self.cancel_drag();
                EventResponse::Handled
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let theme = ctx.theme;

        // Draw background
        ctx.rect(rect, theme.background_secondary);

        let text_color = self.text_color.unwrap_or(theme.foreground);
        let selection_color = self.selection_color.unwrap_or(theme.accent.with_alpha(0.3));
        let hover_color = self.hover_color.unwrap_or(theme.background_hover);
        let font_size = theme.font_size_small;

        // Draw header (search box and filter buttons)
        let filter_labels: Vec<&'static str> = AssetFilter::all_filters()
            .iter()
            .map(|f| f.label())
            .collect();
        let active_filter_index = AssetFilter::all_filters()
            .iter()
            .position(|f| *f == self.active_filter)
            .unwrap_or(0);

        draw_header(
            ctx,
            &HeaderParams {
                panel_rect: rect,
                search_query: &self.search_state.query,
                search_cursor: self.search_state.cursor,
                search_focused: self.search_state.focused,
                search_hovered: self.hover_state.search_box,
                clear_hovered: self.hover_state.clear_button,
                filter_hovered: self.hover_state.filter_button,
                active_filter_index,
                filter_labels: &filter_labels,
            },
        );

        // Draw content area
        let content_rect = self.content_rect();
        ctx.push_clip(content_rect);

        if self.is_filtering() {
            draw_flat_view(
                ctx,
                &FlatViewParams {
                    filtered_results: &self.filtered_results,
                    flat_assets: &self.flat_assets,
                    content_rect,
                    row_height: self.row_height,
                    scroll_offset_y: self.scroll_state.offset_y,
                    scroll_offset_x: self.scroll_state.offset_x,
                    selected: self.selected.as_ref(),
                    hovered: self.hover_state.row,
                    search_query: &self.search_state.query,
                    text_color,
                    selection_color,
                    hover_color,
                    font_size,
                    show_thumbnails: self.show_thumbnails,
                    thumbnail_data: &self.thumbnail_data,
                },
            );
        } else {
            draw_tree_view(
                ctx,
                &TreeViewParams {
                    entries: &self.entries,
                    content_rect,
                    row_height: self.row_height,
                    indent: self.indent,
                    scroll_offset_y: self.scroll_state.offset_y,
                    scroll_offset_x: self.scroll_state.offset_x,
                    selected: self.selected.as_ref(),
                    hovered: self.hover_state.row,
                    text_color,
                    selection_color,
                    hover_color,
                    font_size,
                    show_thumbnails: self.show_thumbnails,
                    thumbnail_data: &self.thumbnail_data,
                },
            );
        }

        ctx.pop_clip();

        // Draw scrollbars
        let (needs_vscroll, needs_hscroll) = self.scrollbar_visibility();
        let vtrack = if needs_vscroll {
            Some(vscrollbar_track_rect(
                rect,
                HEADER_HEIGHT,
                self.visible_height(),
            ))
        } else {
            None
        };
        let vthumb = vtrack.map(|track| {
            vscrollbar_thumb_rect(
                track,
                self.scroll_state.offset_y,
                self.content_height(),
                self.visible_height(),
            )
        });
        let htrack = if needs_hscroll {
            Some(hscrollbar_track_rect(rect, needs_vscroll))
        } else {
            None
        };
        let hthumb = htrack.map(|track| {
            hscrollbar_thumb_rect(
                track,
                self.scroll_state.offset_x,
                self.content_width(),
                self.visible_width(),
            )
        });

        draw_scrollbars(
            ctx,
            &ScrollbarParams {
                vtrack,
                vthumb,
                htrack,
                hthumb,
                dragging_vscrollbar: self.scroll_state.dragging_vscrollbar,
                dragging_hscrollbar: self.scroll_state.dragging_hscrollbar,
            },
        );
    }
}
