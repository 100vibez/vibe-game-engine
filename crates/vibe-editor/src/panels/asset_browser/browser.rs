//! Asset browser widget implementation.
//!
//! Contains the main `AssetBrowser` struct and its Widget implementation.
//! The implementation is split across multiple modules:
//! - `model` - Filesystem scanning, filtering, search logic
//! - `interaction` - Scroll state, hit testing, hover/search state
//! - `tree_view` - Directory tree rendering
//! - `grid_view` - Flat list rendering, header drawing
//! - `events` - Event handling (mouse, keyboard, drag-and-drop)

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use glam::Vec2;

use vibe_ui::draw::DrawContext;
use vibe_ui::event::{EventResponse, UiEvent};
use vibe_ui::layout::LayoutStyle;
use vibe_ui::theme::Color;
use vibe_ui::widget::{EventContext, MeasureContext, Size, Widget, WidgetBase};
use vibe_ui::widgets::tree::TreeNode;

use super::types::{
    AssetBrowserEvent, AssetDragState, AssetEntry, AssetFilter, AssetType, FlatAssetEntry,
};

/// Asset Browser panel widget.
///
/// Displays project assets in a file/folder tree with search and filtering.
pub struct AssetBrowser {
    pub(super) base: WidgetBase,
    /// Root directory to scan for assets.
    pub(super) root_path: PathBuf,
    /// Current path being displayed (for navigation).
    pub(super) current_path: PathBuf,
    /// All asset entries.
    pub(super) entries: Vec<AssetEntry>,
    /// Mapping from node ID to asset entry path.
    pub(super) node_to_path: HashMap<u64, PathBuf>,
    /// Counter for generating unique node IDs.
    pub(super) next_id: u64,
    /// Currently selected asset path.
    pub(super) selected: Option<PathBuf>,
    /// Currently hovered row index.
    pub(super) hovered: Option<usize>,
    /// Pending events to be consumed.
    pub(super) pending_events: Vec<AssetBrowserEvent>,
    /// Search query text.
    pub(super) search_query: String,
    /// Active asset type filter.
    pub(super) active_filter: AssetFilter,
    /// Cached flat list of all assets (non-folders) for filtering.
    pub(super) flat_assets: Vec<FlatAssetEntry>,
    /// Cached filtered results (indices into `flat_assets`).
    pub(super) filtered_results: Vec<usize>,
    /// Whether search box is focused.
    pub(super) search_focused: bool,
    /// Search text cursor position.
    pub(super) search_cursor: usize,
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
    /// Height of the header area (search + filters).
    pub(super) header_height: f32,
    /// Filter button hovered index (0-4 for the 5 filter buttons).
    pub(super) filter_hovered: Option<usize>,
    /// Search box hovered.
    pub(super) search_hovered: bool,
    /// Clear button hovered.
    pub(super) clear_hovered: bool,
    /// Active drag state (if any).
    pub(super) drag_state: Option<AssetDragState>,
    /// Mouse button state tracking - position where mouse was pressed.
    pub(super) mouse_down_position: Option<Vec2>,
    /// Asset where mouse was pressed (path, type, name).
    pub(super) mouse_down_asset: Option<(PathBuf, AssetType, String)>,
    /// Whether to show thumbnails for image assets.
    pub(super) show_thumbnails: bool,
    /// Cached thumbnail pixel data for image assets (RGBA, 32x32 or 48x48).
    pub(super) thumbnail_data: HashMap<PathBuf, (u32, u32, Vec<u8>)>,
    /// Current vertical scroll offset in pixels.
    pub(super) scroll_offset: f32,
    /// Whether the vertical scrollbar is being dragged.
    pub(super) dragging_scrollbar: bool,
    /// Y position when vertical scrollbar drag started.
    pub(super) drag_start_y: f32,
    /// Vertical scroll offset when drag started.
    pub(super) drag_start_scroll: f32,
    /// Current horizontal scroll offset in pixels.
    pub(super) scroll_offset_x: f32,
    /// Whether the horizontal scrollbar is being dragged.
    pub(super) dragging_hscrollbar: bool,
    /// X position when horizontal scrollbar drag started.
    pub(super) drag_start_x: f32,
    /// Horizontal scroll offset when drag started.
    pub(super) drag_start_hscroll: f32,
    /// Estimated maximum content width (updated during drawing).
    #[allow(dead_code)] // Reserved for horizontal scrollbar sizing
    pub(super) max_content_width: f32,
    /// Whether the browser has a valid project loaded.
    /// When false, shows a placeholder message instead of assets.
    pub(super) has_project: bool,
}

impl AssetBrowser {
    /// Height of the search bar row.
    pub(super) const SEARCH_ROW_HEIGHT: f32 = 28.0;
    /// Height of the filter buttons row.
    pub(super) const FILTER_ROW_HEIGHT: f32 = 26.0;
    /// Padding around UI elements.
    pub(super) const PADDING: f32 = 4.0;
    /// Scrollbar width/height in pixels.
    pub(super) const SCROLLBAR_SIZE: f32 = 12.0;
    /// Minimum scrollbar thumb size.
    pub(super) const MIN_THUMB_SIZE: f32 = 20.0;
    /// Scroll speed multiplier for mouse wheel.
    pub(super) const SCROLL_SPEED: f32 = 30.0;
    /// Default content width estimate (for horizontal scroll).
    pub(super) const DEFAULT_CONTENT_WIDTH: f32 = 400.0;

    /// Creates a new asset browser with the given root path.
    pub fn new(root_path: impl Into<PathBuf>) -> Self {
        let root_path = root_path.into();
        let current_path = root_path.clone();

        let browser = Self {
            base: WidgetBase::new("AssetBrowser").with_focusable(true),
            root_path,
            current_path,
            entries: Vec::new(),
            node_to_path: HashMap::new(),
            next_id: 1,
            selected: None,
            hovered: None,
            pending_events: Vec::new(),
            search_query: String::new(),
            active_filter: AssetFilter::All,
            flat_assets: Vec::new(),
            filtered_results: Vec::new(),
            search_focused: false,
            search_cursor: 0,
            row_height: 22.0,
            indent: 16.0,
            show_hidden: false,
            last_click_time: 0,
            last_click_id: None,
            double_click_threshold: 400, // 400ms for double-click
            text_color: None,
            selection_color: None,
            hover_color: None,
            current_time: 0,
            header_height: Self::SEARCH_ROW_HEIGHT + Self::FILTER_ROW_HEIGHT + Self::PADDING * 2.0,
            filter_hovered: None,
            search_hovered: false,
            clear_hovered: false,
            drag_state: None,
            mouse_down_position: None,
            mouse_down_asset: None,
            show_thumbnails: true,
            thumbnail_data: HashMap::new(),
            scroll_offset: 0.0,
            dragging_scrollbar: false,
            drag_start_y: 0.0,
            drag_start_scroll: 0.0,
            scroll_offset_x: 0.0,
            dragging_hscrollbar: false,
            drag_start_x: 0.0,
            drag_start_hscroll: 0.0,
            max_content_width: Self::DEFAULT_CONTENT_WIDTH,
            has_project: false, // No project until one is explicitly set
        };

        // Don't scan on construction - wait for project to be set
        browser
    }

    // =========================================================================
    // Builder Methods
    // =========================================================================
    // Note: These builder methods form part of the public API for AssetBrowser
    // configuration. They're not all used yet but are provided for consistency
    // and future extensibility.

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
    #[allow(dead_code)] // Public API for customization
    pub fn with_indent(mut self, indent: f32) -> Self {
        self.indent = indent;
        self
    }

    /// Sets the text color.
    #[allow(dead_code)] // Public API for customization
    pub fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Sets the selection color.
    #[allow(dead_code)] // Public API for customization
    pub fn with_selection_color(mut self, color: Color) -> Self {
        self.selection_color = Some(color);
        self
    }

    /// Sets the hover color.
    #[allow(dead_code)] // Public API for customization
    pub fn with_hover_color(mut self, color: Color) -> Self {
        self.hover_color = Some(color);
        self
    }

    /// Sets whether to show hidden files.
    #[allow(dead_code)] // Public API for customization
    pub fn with_show_hidden(mut self, show: bool) -> Self {
        self.show_hidden = show;
        self
    }

    /// Sets whether to show thumbnails for image assets.
    #[allow(dead_code)] // Public API for customization
    pub fn with_show_thumbnails(mut self, show: bool) -> Self {
        self.show_thumbnails = show;
        self
    }

    // =========================================================================
    // Public Accessors
    // =========================================================================
    // Note: These accessors form part of the public API. Some are used internally,
    // others are provided for external code to query/modify widget state.

    /// Returns whether thumbnails are enabled for display.
    #[allow(dead_code)] // Public API
    pub fn show_thumbnails(&self) -> bool {
        self.show_thumbnails
    }

    /// Sets whether to show thumbnails for image assets.
    #[allow(dead_code)] // Public API
    pub fn set_show_thumbnails(&mut self, show: bool) {
        self.show_thumbnails = show;
    }

    /// Sets thumbnail data for a specific asset path.
    pub fn set_thumbnail(&mut self, path: PathBuf, width: u32, height: u32, data: Vec<u8>) {
        self.thumbnail_data.insert(path, (width, height, data));
    }

    /// Gets thumbnail data for a specific asset path, if available.
    #[allow(dead_code)] // Public API for thumbnail rendering
    pub fn get_thumbnail(&self, path: &Path) -> Option<&(u32, u32, Vec<u8>)> {
        self.thumbnail_data.get(path)
    }

    /// Checks if thumbnail data exists for a path.
    #[allow(dead_code)] // Public API for thumbnail caching
    pub fn has_thumbnail(&self, path: &Path) -> bool {
        self.thumbnail_data.contains_key(path)
    }

    /// Clears all cached thumbnail data.
    #[allow(dead_code)] // Public API for cache management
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

    /// Returns paths of mesh assets that need thumbnails.
    pub fn get_mesh_paths_needing_thumbnails(&self) -> Vec<PathBuf> {
        self.flat_assets
            .iter()
            .filter(|asset| {
                matches!(asset.asset_type, AssetType::Gltf | AssetType::Glb)
                    && !self.thumbnail_data.contains_key(&asset.path)
            })
            .map(|asset| asset.path.clone())
            .collect()
    }

    /// Returns the currently selected asset path.
    #[allow(dead_code)] // Public API for selection tracking
    pub fn selected(&self) -> Option<&PathBuf> {
        self.selected.as_ref()
    }

    /// Sets the selected asset path.
    #[allow(dead_code)] // Public API for selection management
    pub fn set_selected(&mut self, path: Option<PathBuf>) {
        self.selected = path;
    }

    /// Returns the current search query.
    #[allow(dead_code)] // Public API for query inspection
    pub fn search_query(&self) -> &str {
        &self.search_query
    }

    /// Sets the search query and updates filtered results.
    #[allow(dead_code)] // Public API for search control
    pub fn set_search(&mut self, query: impl Into<String>) {
        let query = query.into();
        if self.search_query != query {
            self.search_query = query.clone();
            self.search_cursor = self.search_query.len();
            self.update_filtered_results();
            self.pending_events
                .push(AssetBrowserEvent::SearchChanged(query));
        }
    }

    /// Clears the search query.
    pub fn clear_search(&mut self) {
        if !self.search_query.is_empty() {
            self.search_query.clear();
            self.search_cursor = 0;
            self.update_filtered_results();
            self.pending_events
                .push(AssetBrowserEvent::SearchChanged(String::new()));
        }
    }

    /// Returns the current filter query (deprecated, use `search_query`).
    #[deprecated(note = "Use search_query() instead")]
    #[allow(dead_code)] // Deprecated but kept for backwards compatibility
    pub fn filter_query(&self) -> &str {
        &self.search_query
    }

    /// Sets the filter query (deprecated, use `set_search`).
    #[deprecated(note = "Use set_search() instead")]
    #[allow(dead_code)] // Deprecated but kept for backwards compatibility
    pub fn set_filter(&mut self, query: impl Into<String>) {
        self.set_search(query);
    }

    /// Clears the filter query (deprecated, use `clear_search`).
    #[deprecated(note = "Use clear_search() instead")]
    #[allow(dead_code)] // Deprecated but kept for backwards compatibility
    pub fn clear_filter(&mut self) {
        self.clear_search();
    }

    /// Returns the active asset type filter.
    #[allow(dead_code)] // Public API for filter inspection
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

    /// Drains and returns pending events.
    pub fn take_events(&mut self) -> Vec<AssetBrowserEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// Returns true if there are pending events.
    #[allow(dead_code)] // Public API for event polling
    pub fn has_events(&self) -> bool {
        !self.pending_events.is_empty()
    }

    /// Gets the root path.
    #[allow(dead_code)] // Public API for path inspection
    pub fn root_path(&self) -> &Path {
        &self.root_path
    }

    /// Sets a new root path and refreshes.
    ///
    /// This clears the current selection, search query, thumbnails, and scroll position
    /// before scanning the new root directory. Also marks the browser as having a valid
    /// project loaded.
    pub fn set_root_path(&mut self, path: impl Into<PathBuf>) {
        self.root_path = path.into();
        self.current_path = self.root_path.clone();
        // Clear state from previous root
        self.selected = None;
        self.search_query.clear();
        self.search_cursor = 0;
        self.thumbnail_data.clear();
        self.scroll_offset = 0.0;
        self.scroll_offset_x = 0.0;
        self.has_project = true;
        self.refresh();
    }

    /// Clears the browser to show an empty/no-project state.
    ///
    /// This removes all entries and shows a placeholder message.
    #[allow(dead_code)] // Public API for project lifecycle
    pub fn clear_project(&mut self) {
        self.has_project = false;
        self.entries.clear();
        self.flat_assets.clear();
        self.filtered_results.clear();
        self.node_to_path.clear();
        self.selected = None;
        self.search_query.clear();
        self.search_cursor = 0;
        self.thumbnail_data.clear();
        self.scroll_offset = 0.0;
        self.scroll_offset_x = 0.0;
    }

    /// Returns whether the browser has a valid project loaded.
    #[allow(dead_code)] // Public API for project state
    pub fn has_project(&self) -> bool {
        self.has_project
    }

    /// Updates the current time (call this each frame for double-click detection).
    #[allow(dead_code)] // Public API for timing updates
    pub fn update_time(&mut self, current_time_ms: u64) {
        self.current_time = current_time_ms;
    }

    /// Converts entries to tree nodes for display.
    #[allow(dead_code)] // Public API for tree rendering
    pub fn to_tree_nodes(&self) -> Vec<TreeNode> {
        self.entries.iter().map(AssetEntry::to_tree_node).collect()
    }

    // =========================================================================
    // Folder Operations
    // =========================================================================

    /// Toggles the expanded state of a folder.
    pub fn toggle_folder(&mut self, id: u64) {
        if let Some(entry) = self.find_entry_by_id_mut(id) {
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
    #[allow(dead_code)] // Public API for folder navigation
    pub fn expand_folder(&mut self, id: u64) {
        let path = if let Some(entry) = self.find_entry_by_id_mut(id) {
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
    #[allow(dead_code)] // Public API for folder navigation
    pub fn collapse_folder(&mut self, id: u64) {
        let path = if let Some(entry) = self.find_entry_by_id_mut(id) {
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
    #[allow(dead_code)] // Public API for bulk folder operations
    pub fn expand_all(&mut self) {
        fn expand_recursive(entries: &mut [AssetEntry]) {
            for entry in entries {
                if entry.is_folder() {
                    entry.expanded = true;
                    expand_recursive(&mut entry.children);
                }
            }
        }
        expand_recursive(&mut self.entries);
    }

    /// Collapses all folders.
    #[allow(dead_code)] // Public API for bulk folder operations
    pub fn collapse_all(&mut self) {
        fn collapse_recursive(entries: &mut [AssetEntry]) {
            for entry in entries {
                if entry.is_folder() {
                    entry.expanded = false;
                    collapse_recursive(&mut entry.children);
                }
            }
        }
        collapse_recursive(&mut self.entries);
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
            self.count_visible_rows()
        };
        let content_height = visible_rows as f32 * self.row_height;
        Size::new(250.0, self.header_height + content_height)
    }

    fn handle_event(&mut self, ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        self.handle_ui_event(ctx, event)
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let theme = ctx.theme;

        // Draw background
        ctx.rect(rect, theme.background_secondary);

        let text_color = self.text_color.unwrap_or(theme.foreground);
        let font_size = theme.font_size_small;

        // Show placeholder if no project is loaded
        if !self.has_project {
            let message = "No project loaded";
            let hint = "Open or create a project to browse assets";
            let center_y = rect.y + rect.height / 2.0;
            let msg_y = center_y - font_size;
            let hint_y = center_y + 4.0;

            ctx.text(
                message,
                Vec2::new(rect.x + 16.0, msg_y),
                font_size,
                theme.foreground_disabled,
            );
            ctx.text(
                hint,
                Vec2::new(rect.x + 16.0, hint_y),
                font_size * 0.9,
                theme.foreground_disabled.with_alpha(0.6),
            );
            return;
        }

        let selection_color = self.selection_color.unwrap_or(theme.accent.with_alpha(0.3));
        let hover_color = self.hover_color.unwrap_or(theme.background_hover);

        // Draw header (search box and filter buttons)
        self.draw_header(ctx, font_size);

        // Draw content area
        let content_rect = self.content_rect();
        let hscroll = self.scroll_offset_x;

        // Clip content to prevent overflow
        ctx.push_clip(content_rect);

        if self.is_filtering() {
            self.draw_flat_list(
                ctx,
                content_rect,
                text_color,
                selection_color,
                hover_color,
                font_size,
                hscroll,
            );
        } else {
            self.draw_tree_view(
                ctx,
                content_rect,
                text_color,
                selection_color,
                hover_color,
                font_size,
                hscroll,
            );
        }

        // End content clipping
        ctx.pop_clip();

        // Draw scrollbars
        self.draw_scrollbars(ctx);
    }
}
