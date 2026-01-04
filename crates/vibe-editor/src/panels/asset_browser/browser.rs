//! Asset browser widget implementation.
//!
//! Contains the main `AssetBrowser` struct and its Widget implementation.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use glam::Vec2;

use vibe_ui::draw::DrawContext;
use vibe_ui::event::{ButtonState, EventResponse, KeyCode, MouseButton, UiEvent};
use vibe_ui::layout::LayoutStyle;
use vibe_ui::theme::Color;
use vibe_ui::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};
use vibe_ui::widgets::tree::TreeNode;

use super::types::{
    AssetBrowserEvent, AssetDragState, AssetEntry, AssetFilter, AssetType, FlatAssetEntry,
};

/// Minimum distance (in pixels) mouse must move to start a drag.
const DRAG_THRESHOLD: f32 = 5.0;

/// Asset Browser panel widget.
///
/// Displays project assets in a file/folder tree with search and filtering.
pub struct AssetBrowser {
    base: WidgetBase,
    /// Root directory to scan for assets.
    root_path: PathBuf,
    /// Current path being displayed (for navigation).
    current_path: PathBuf,
    /// All asset entries.
    entries: Vec<AssetEntry>,
    /// Mapping from node ID to asset entry path.
    node_to_path: HashMap<u64, PathBuf>,
    /// Counter for generating unique node IDs.
    next_id: u64,
    /// Currently selected asset path.
    selected: Option<PathBuf>,
    /// Currently hovered row index.
    hovered: Option<usize>,
    /// Pending events to be consumed.
    pending_events: Vec<AssetBrowserEvent>,
    /// Search query text.
    search_query: String,
    /// Active asset type filter.
    active_filter: AssetFilter,
    /// Cached flat list of all assets (non-folders) for filtering.
    flat_assets: Vec<FlatAssetEntry>,
    /// Cached filtered results (indices into flat_assets).
    filtered_results: Vec<usize>,
    /// Whether search box is focused.
    search_focused: bool,
    /// Search text cursor position.
    search_cursor: usize,
    /// Row height in pixels.
    pub row_height: f32,
    /// Indentation per level in pixels.
    pub indent: f32,
    /// Whether to show hidden files.
    pub show_hidden: bool,
    /// Last click time for double-click detection (in milliseconds).
    last_click_time: u64,
    /// Last clicked item ID for double-click detection.
    last_click_id: Option<u64>,
    /// Time threshold for double-click in milliseconds.
    double_click_threshold: u64,
    /// Custom text color.
    pub text_color: Option<Color>,
    /// Custom selection color.
    pub selection_color: Option<Color>,
    /// Custom hover color.
    pub hover_color: Option<Color>,
    /// Current timestamp for double-click detection.
    current_time: u64,
    /// Height of the header area (search + filters).
    header_height: f32,
    /// Filter button hovered index (0-4 for the 5 filter buttons).
    filter_hovered: Option<usize>,
    /// Search box hovered.
    search_hovered: bool,
    /// Clear button hovered.
    clear_hovered: bool,
    /// Active drag state (if any).
    drag_state: Option<AssetDragState>,
    /// Mouse button state tracking - position where mouse was pressed.
    mouse_down_position: Option<Vec2>,
    /// Asset where mouse was pressed (path, type, name).
    mouse_down_asset: Option<(PathBuf, AssetType, String)>,
    /// Whether to show thumbnails for image assets.
    /// Note: The actual ThumbnailCache is managed externally (in EditorApp or EditorState)
    /// since Widget requires Sync and ThumbnailCache uses channels.
    show_thumbnails: bool,
    /// Cached thumbnail pixel data for image assets (RGBA, 32x32 or 48x48).
    /// Keyed by absolute path. Data is (width, height, rgba_pixels).
    thumbnail_data: HashMap<PathBuf, (u32, u32, Vec<u8>)>,
    /// Current vertical scroll offset in pixels.
    scroll_offset: f32,
    /// Whether the vertical scrollbar is being dragged.
    dragging_scrollbar: bool,
    /// Y position when vertical scrollbar drag started.
    drag_start_y: f32,
    /// Vertical scroll offset when drag started.
    drag_start_scroll: f32,
    /// Current horizontal scroll offset in pixels.
    scroll_offset_x: f32,
    /// Whether the horizontal scrollbar is being dragged.
    dragging_hscrollbar: bool,
    /// X position when horizontal scrollbar drag started.
    drag_start_x: f32,
    /// Horizontal scroll offset when drag started.
    drag_start_hscroll: f32,
    /// Estimated maximum content width (updated during drawing).
    max_content_width: f32,
}

impl AssetBrowser {
    /// Height of the search bar row.
    const SEARCH_ROW_HEIGHT: f32 = 28.0;
    /// Height of the filter buttons row.
    const FILTER_ROW_HEIGHT: f32 = 26.0;
    /// Padding around UI elements.
    const PADDING: f32 = 4.0;
    /// Scrollbar width/height in pixels.
    const SCROLLBAR_SIZE: f32 = 12.0;
    /// Minimum scrollbar thumb size.
    const MIN_THUMB_SIZE: f32 = 20.0;
    /// Scroll speed multiplier for mouse wheel.
    const SCROLL_SPEED: f32 = 30.0;
    /// Default content width estimate (for horizontal scroll).
    const DEFAULT_CONTENT_WIDTH: f32 = 400.0;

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
    ///
    /// Note: The actual ThumbnailCache is managed externally (e.g., in EditorApp)
    /// since Widget requires Sync and ThumbnailCache uses channels for async generation.
    /// This setting only controls whether the AssetBrowser UI should display thumbnails.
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
    ///
    /// The data should be RGBA pixel data with the specified dimensions.
    /// This data is used by the draw method to render image previews.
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
    ///
    /// This returns all image assets (PNG, JPG, etc.) in the browser
    /// that don't already have thumbnail data cached.
    pub fn get_image_paths_needing_thumbnails(&self) -> Vec<PathBuf> {
        self.flat_assets
            .iter()
            .filter(|asset| {
                // Only image types need thumbnails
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
        &self.search_query
    }

    /// Sets the search query and updates filtered results.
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

    /// Returns the current filter query (deprecated, use search_query).
    #[deprecated(note = "Use search_query() instead")]
    pub fn filter_query(&self) -> &str {
        &self.search_query
    }

    /// Sets the filter query (deprecated, use set_search).
    #[deprecated(note = "Use set_search() instead")]
    pub fn set_filter(&mut self, query: impl Into<String>) {
        self.set_search(query);
    }

    /// Clears the filter query (deprecated, use clear_search).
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
        !self.search_query.is_empty() || self.active_filter != AssetFilter::All
    }

    /// Updates the filtered results based on search query and active filter.
    fn update_filtered_results(&mut self) {
        self.filtered_results.clear();

        let query_lower = self.search_query.to_lowercase();

        for (idx, asset) in self.flat_assets.iter().enumerate() {
            // Check if asset type matches the filter
            if !self.active_filter.matches(asset.asset_type) {
                continue;
            }

            // Check if name or path matches the search query
            if !query_lower.is_empty() {
                let name_matches = asset.name.to_lowercase().contains(&query_lower);
                let path_matches = asset.relative_path.to_lowercase().contains(&query_lower);
                if !name_matches && !path_matches {
                    continue;
                }
            }

            self.filtered_results.push(idx);
        }

        log::debug!(
            "Asset browser filter updated: {} results (query='{}', filter={:?})",
            self.filtered_results.len(),
            self.search_query,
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
            self.scan_directory(&self.root_path.clone(), 0);
        }

        // Sort entries: folders first, then alphabetically
        self.sort_entries();

        // Build flat asset list for filtering
        self.build_flat_assets();

        // Update filtered results
        self.update_filtered_results();

        log::debug!(
            "Asset browser refreshed: {} entries, {} assets from {:?}",
            self.entries.len(),
            self.flat_assets.len(),
            self.root_path
        );
    }

    /// Builds the flat asset list from the tree structure.
    fn build_flat_assets(&mut self) {
        fn collect_assets(
            entries: &[AssetEntry],
            root: &Path,
            flat_assets: &mut Vec<FlatAssetEntry>,
        ) {
            for entry in entries {
                if !entry.is_folder() {
                    flat_assets.push(FlatAssetEntry {
                        id: entry.id,
                        path: entry.path.clone(),
                        name: entry.name.clone(),
                        relative_path: entry.relative_path(root),
                        asset_type: entry.asset_type,
                    });
                }
                collect_assets(&entry.children, root, flat_assets);
            }
        }

        self.flat_assets.clear();
        let root = self.root_path.clone();
        collect_assets(&self.entries, &root, &mut self.flat_assets);
    }

    /// Recursively scans a directory and adds entries.
    fn scan_directory(&mut self, path: &Path, depth: usize) -> Vec<AssetEntry> {
        let mut entries = Vec::new();

        let read_dir = match fs::read_dir(path) {
            Ok(rd) => rd,
            Err(e) => {
                log::warn!("Failed to read directory {:?}: {}", path, e);
                return entries;
            }
        };

        for entry in read_dir.flatten() {
            let entry_path = entry.path();

            // Skip hidden files/folders if not showing them
            if !self.show_hidden {
                if let Some(name) = entry_path.file_name().and_then(|n| n.to_str()) {
                    if name.starts_with('.') {
                        continue;
                    }
                }
            }

            let id = self.next_id;
            self.next_id += 1;

            let mut asset_entry = AssetEntry::new(id, entry_path.clone());

            // Store mapping
            self.node_to_path.insert(id, entry_path.clone());

            // Recursively scan subdirectories
            if asset_entry.is_folder() {
                asset_entry.children = self.scan_directory(&entry_path, depth + 1);
                // Start folders as expanded at root level
                asset_entry.expanded = depth == 0;
            }

            // Only add supported asset types or folders
            if asset_entry.is_folder() || asset_entry.asset_type.is_asset() {
                entries.push(asset_entry);
            }
        }

        // Store root-level entries
        if depth == 0 {
            self.entries = entries.clone();
        }

        entries
    }

    /// Sorts entries: folders first, then alphabetically by name.
    fn sort_entries(&mut self) {
        fn sort_recursive(entries: &mut [AssetEntry]) {
            entries.sort_by(|a, b| {
                // Folders first
                match (a.is_folder(), b.is_folder()) {
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                }
            });
            for entry in entries.iter_mut() {
                sort_recursive(&mut entry.children);
            }
        }
        sort_recursive(&mut self.entries);
    }

    /// Finds an entry by ID.
    fn find_entry_by_id(&self, id: u64) -> Option<&AssetEntry> {
        fn find_recursive(entries: &[AssetEntry], id: u64) -> Option<&AssetEntry> {
            for entry in entries {
                if entry.id == id {
                    return Some(entry);
                }
                if let Some(found) = find_recursive(&entry.children, id) {
                    return Some(found);
                }
            }
            None
        }
        find_recursive(&self.entries, id)
    }

    /// Finds a mutable entry by ID.
    fn find_entry_by_id_mut(&mut self, id: u64) -> Option<&mut AssetEntry> {
        fn find_recursive(entries: &mut [AssetEntry], id: u64) -> Option<&mut AssetEntry> {
            for entry in entries {
                if entry.id == id {
                    return Some(entry);
                }
                if let Some(found) = find_recursive(&mut entry.children, id) {
                    return Some(found);
                }
            }
            None
        }
        find_recursive(&mut self.entries, id)
    }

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

    /// Counts the total visible rows in tree mode.
    fn count_visible_rows(&self) -> usize {
        fn count_recursive(entries: &[AssetEntry]) -> usize {
            let mut count = entries.len();
            for entry in entries {
                if entry.expanded {
                    count += count_recursive(&entry.children);
                }
            }
            count
        }
        count_recursive(&self.entries)
    }

    /// Finds which entry is at the given Y position in tree mode.
    /// Returns (entry_id, depth, is_folder, is_on_arrow).
    fn entry_at_y(&self, y: f32, click_x: f32) -> Option<(u64, usize, bool, bool)> {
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

    /// Converts entries to tree nodes for display.
    pub fn to_tree_nodes(&self) -> Vec<TreeNode> {
        self.entries.iter().map(|e| e.to_tree_node()).collect()
    }

    /// Updates the current time (call this each frame for double-click detection).
    pub fn update_time(&mut self, current_time_ms: u64) {
        self.current_time = current_time_ms;
    }

    /// Calculates the search box rectangle.
    fn search_box_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(
            rect.x + Self::PADDING,
            rect.y + Self::PADDING,
            rect.width - Self::PADDING * 2.0 - 24.0, // Leave room for clear button
            Self::SEARCH_ROW_HEIGHT - Self::PADDING,
        )
    }

    /// Calculates the clear button rectangle.
    fn clear_button_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(
            rect.x + rect.width - Self::PADDING - 20.0,
            rect.y + Self::PADDING,
            20.0,
            Self::SEARCH_ROW_HEIGHT - Self::PADDING,
        )
    }

    /// Calculates the rectangle for a filter button (0-4).
    fn filter_button_rect(&self, index: usize) -> Rect {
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
    fn content_rect(&self) -> Rect {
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

    /// Determines scrollbar visibility without circular dependency.
    /// Returns (needs_vertical, needs_horizontal).
    fn scrollbar_visibility(&self) -> (bool, bool) {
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
    fn visible_height(&self) -> f32 {
        let (_, needs_hscroll) = self.scrollbar_visibility();
        let hscroll_height = if needs_hscroll {
            Self::SCROLLBAR_SIZE
        } else {
            0.0
        };
        (self.base.rect.height - self.header_height - hscroll_height).max(0.0)
    }

    /// Returns the visible width for content (excluding vertical scrollbar).
    fn visible_width(&self) -> f32 {
        let (needs_vscroll, _) = self.scrollbar_visibility();
        let vscroll_width = if needs_vscroll {
            Self::SCROLLBAR_SIZE
        } else {
            0.0
        };
        (self.base.rect.width - vscroll_width).max(0.0)
    }

    /// Returns the total content height based on visible rows.
    fn content_height(&self) -> f32 {
        let row_count = if self.is_filtering() {
            self.filtered_results.len()
        } else {
            self.count_visible_rows()
        };
        row_count as f32 * self.row_height
    }

    /// Returns the maximum scroll offset.
    fn max_scroll(&self) -> f32 {
        (self.content_height() - self.visible_height()).max(0.0)
    }

    /// Clamps the scroll offset to valid range.
    fn clamp_scroll(&mut self) {
        self.scroll_offset = self.scroll_offset.clamp(0.0, self.max_scroll());
    }

    /// Returns whether a vertical scrollbar is needed.
    fn needs_scrollbar(&self) -> bool {
        self.scrollbar_visibility().0
    }

    /// Returns the scrollbar track rectangle.
    fn scrollbar_track_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(
            rect.x + rect.width - Self::SCROLLBAR_SIZE,
            rect.y + self.header_height,
            Self::SCROLLBAR_SIZE,
            self.visible_height(),
        )
    }

    /// Returns the scrollbar thumb rectangle.
    fn scrollbar_thumb_rect(&self) -> Rect {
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
    fn handle_scrollbar_drag(&mut self, mouse_y: f32) {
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
    // Horizontal Scroll Methods
    // =========================================================================

    /// Returns the raw content width without considering scrollbar visibility.
    /// Used by scrollbar_visibility to avoid circular dependency.
    fn raw_content_width(&self) -> f32 {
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
    fn content_width(&self) -> f32 {
        self.raw_content_width()
    }

    /// Returns the maximum horizontal scroll offset.
    fn max_hscroll(&self) -> f32 {
        (self.content_width() - self.visible_width()).max(0.0)
    }

    /// Clamps the horizontal scroll offset to valid range.
    fn clamp_hscroll(&mut self) {
        self.scroll_offset_x = self.scroll_offset_x.clamp(0.0, self.max_hscroll());
    }

    /// Returns whether a horizontal scrollbar is needed.
    fn needs_hscrollbar(&self) -> bool {
        self.scrollbar_visibility().1
    }

    /// Returns the horizontal scrollbar track rectangle.
    fn hscrollbar_track_rect(&self) -> Rect {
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
    fn hscrollbar_thumb_rect(&self) -> Rect {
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
    fn handle_hscrollbar_drag(&mut self, mouse_x: f32) {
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

    /// Updates the estimated content width based on the widest content.
    fn update_content_width(&mut self, width: f32) {
        if width > self.max_content_width {
            self.max_content_width = width;
        }
    }

    /// Inserts a character into the search query at the cursor position.
    fn insert_search_char(&mut self, c: char) {
        self.search_query.insert(self.search_cursor, c);
        self.search_cursor += c.len_utf8();
        self.update_filtered_results();
        self.pending_events
            .push(AssetBrowserEvent::SearchChanged(self.search_query.clone()));
    }

    /// Deletes the character before the cursor in the search query.
    fn delete_search_char(&mut self) {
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

    /// Finds matching ranges in text for highlighting.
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

    /// Calculates the average color from RGBA pixel data.
    ///
    /// Samples pixels from the thumbnail data to compute an average color
    /// that represents the image content for display as a colored rectangle.
    fn average_color_from_rgba(data: &[u8], width: u32, height: u32) -> Color {
        if data.is_empty() || width == 0 || height == 0 {
            return Color::from_rgba8(128, 128, 128, 255);
        }

        let total_pixels = (width * height) as usize;
        let expected_size = total_pixels * 4;

        if data.len() < expected_size {
            return Color::from_rgba8(128, 128, 128, 255);
        }

        // Sample a subset of pixels for performance (every 4th pixel)
        let sample_step = 4.max(1);
        let mut r_sum: u64 = 0;
        let mut g_sum: u64 = 0;
        let mut b_sum: u64 = 0;
        let mut count: u64 = 0;

        for i in (0..total_pixels).step_by(sample_step) {
            let offset = i * 4;
            if offset + 3 < data.len() {
                r_sum += data[offset] as u64;
                g_sum += data[offset + 1] as u64;
                b_sum += data[offset + 2] as u64;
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

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseMove { position } => {
                // Check for drag initiation if mouse button is held on an asset
                if let (Some(down_pos), Some((path, asset_type, name))) =
                    (&self.mouse_down_position, &self.mouse_down_asset)
                {
                    let distance = (*position - *down_pos).length();

                    // Start drag if threshold exceeded and not already dragging
                    if distance >= DRAG_THRESHOLD && self.drag_state.is_none() {
                        self.drag_state = Some(AssetDragState {
                            path: path.clone(),
                            asset_type: *asset_type,
                            name: name.clone(),
                            start_position: *down_pos,
                            current_position: *position,
                            drag_active: true,
                        });
                        self.pending_events.push(AssetBrowserEvent::DragStart {
                            path: path.clone(),
                            asset_type: *asset_type,
                        });
                    }
                }

                // Update drag position while dragging
                if let Some(ref mut drag) = self.drag_state {
                    if drag.drag_active {
                        drag.current_position = *position;
                        self.pending_events.push(AssetBrowserEvent::DragMove {
                            path: drag.path.clone(),
                            asset_type: drag.asset_type,
                            position: *position,
                        });
                        return EventResponse::Handled;
                    }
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
                if !rect.contains(*position) {
                    self.hovered = None;
                    self.filter_hovered = None;
                    self.search_hovered = false;
                    self.clear_hovered = false;
                    return EventResponse::Ignored;
                }

                // Check search box hover
                self.search_hovered = self.search_box_rect().contains(*position);

                // Check clear button hover
                self.clear_hovered =
                    !self.search_query.is_empty() && self.clear_button_rect().contains(*position);

                // Check filter button hovers
                self.filter_hovered = None;
                for i in 0..5 {
                    if self.filter_button_rect(i).contains(*position) {
                        self.filter_hovered = Some(i);
                        break;
                    }
                }

                // Check content area hover
                let content_rect = self.content_rect();
                if content_rect.contains(*position) {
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

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => {
                let rect = self.base.rect;
                if !rect.contains(*position) {
                    self.search_focused = false;
                    return EventResponse::Ignored;
                }

                // Check if clicked on search box
                if self.search_box_rect().contains(*position) {
                    self.search_focused = true;
                    return EventResponse::Handled;
                } else {
                    self.search_focused = false;
                }

                // Check if clicked on clear button
                if !self.search_query.is_empty() && self.clear_button_rect().contains(*position) {
                    self.clear_search();
                    return EventResponse::Handled;
                }

                // Check if clicked on a filter button
                for (i, filter) in AssetFilter::all_filters().iter().enumerate() {
                    if self.filter_button_rect(i).contains(*position) {
                        self.set_asset_filter(*filter);
                        return EventResponse::Handled;
                    }
                }

                // Check if clicked on vertical scrollbar
                if self.needs_scrollbar() {
                    let thumb = self.scrollbar_thumb_rect();
                    if thumb.contains(*position) {
                        // Start scrollbar drag
                        self.dragging_scrollbar = true;
                        self.drag_start_y = position.y;
                        self.drag_start_scroll = self.scroll_offset;
                        return EventResponse::Handled;
                    }

                    // Check track click (page scroll)
                    let track = self.scrollbar_track_rect();
                    if track.contains(*position) {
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
                    if thumb.contains(*position) {
                        // Start horizontal scrollbar drag
                        self.dragging_hscrollbar = true;
                        self.drag_start_x = position.x;
                        self.drag_start_hscroll = self.scroll_offset_x;
                        return EventResponse::Handled;
                    }

                    // Check track click (page scroll)
                    let track = self.hscrollbar_track_rect();
                    if track.contains(*position) {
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
                if !content_rect.contains(*position) {
                    return EventResponse::Ignored;
                }

                let local_x = position.x - content_rect.x;
                let local_y = position.y - content_rect.y + self.scroll_offset;

                if self.is_filtering() {
                    // Handle click in filtered flat list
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
                                    self.mouse_down_position = Some(*position);
                                    self.mouse_down_asset = Some((path, asset_type, name));
                                }
                            }

                            return EventResponse::Handled;
                        }
                    }
                } else {
                    // Handle click in tree view
                    if let Some((id, _depth, is_folder, is_on_arrow)) =
                        self.entry_at_y(local_y, local_x)
                    {
                        // Handle arrow click for folder expand/collapse
                        if is_folder && is_on_arrow {
                            self.toggle_folder(id);
                            return EventResponse::Handled;
                        }

                        // Get entry info before modifying state
                        let (path, asset_type, name) =
                            if let Some(entry) = self.find_entry_by_id(id) {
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
                                self.mouse_down_position = Some(*position);
                                self.mouse_down_asset = Some((path, asset_type, name));
                            }
                        }

                        return EventResponse::Handled;
                    }
                }

                EventResponse::Ignored
            }

            UiEvent::KeyDown { key, modifiers: _ } if self.search_focused => match key {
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
            },

            UiEvent::CharInput { char } if self.search_focused => {
                if !char.is_control() {
                    self.insert_search_char(*char);
                    EventResponse::Handled
                } else {
                    EventResponse::Ignored
                }
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Released,
                position,
                ..
            } => {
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
                            position: *position,
                        });
                    }
                }

                // Clear drag state
                self.drag_state = None;
                self.mouse_down_position = None;
                self.mouse_down_asset = None;

                EventResponse::Handled
            }

            UiEvent::MouseWheel { delta, position } => {
                let rect = self.base.rect;
                if !rect.contains(*position) {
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

                let in_scroll_area = content_rect.contains(*position)
                    || vscrollbar_area.map_or(false, |r| r.contains(*position))
                    || hscrollbar_area.map_or(false, |r| r.contains(*position));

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

            UiEvent::FocusLost => {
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

        // =========================================================================
        // Draw Content Area (Tree or Flat List)
        // =========================================================================
        let content_rect = self.content_rect();

        // Clip content to prevent overflow
        ctx.push_clip(content_rect);

        // Horizontal scroll offset for content
        let hscroll = self.scroll_offset_x;

        if self.is_filtering() {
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

                    // Check if we should draw a thumbnail for this image asset
                    let is_image = matches!(asset.asset_type, AssetType::Png | AssetType::Jpg);
                    let thumbnail_drawn = if self.show_thumbnails && is_image {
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
        } else {
            // Draw tree view
            let mut y_offset = 0.0;
            let mut visible_row = 0;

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
                        let indent_x =
                            content_rect.x + (depth as f32 * browser.indent) - hscroll_offset;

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

                        // Check if we should draw a thumbnail for this image asset
                        let is_image = matches!(entry.asset_type, AssetType::Png | AssetType::Jpg);
                        let thumbnail_drawn = if browser.show_thumbnails && is_image {
                            if let Some((width, height, data)) =
                                browser.thumbnail_data.get(&entry.path)
                            {
                                // Draw a colored rectangle representing the thumbnail
                                let thumb_size = font_size;
                                let thumb_rect =
                                    Rect::new(label_x, label_y, thumb_size, thumb_size);
                                // Calculate average color from thumbnail data
                                let avg_color =
                                    AssetBrowser::average_color_from_rgba(data, *width, *height);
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

        // End content clipping
        ctx.pop_clip();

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

#[cfg(test)]
mod tests {
    use super::*;

    // =========================================================================
    // AssetType tests
    // =========================================================================

    #[test]
    fn test_asset_type_from_extension() {
        assert_eq!(AssetType::from_extension("gltf"), AssetType::Gltf);
        assert_eq!(AssetType::from_extension("GLTF"), AssetType::Gltf);
        assert_eq!(AssetType::from_extension("glb"), AssetType::Glb);
        assert_eq!(AssetType::from_extension("png"), AssetType::Png);
        assert_eq!(AssetType::from_extension("jpg"), AssetType::Jpg);
        assert_eq!(AssetType::from_extension("jpeg"), AssetType::Jpg);
        assert_eq!(AssetType::from_extension("vibe"), AssetType::VibeScene);
        assert_eq!(AssetType::from_extension("json"), AssetType::VibeScene);
        assert_eq!(AssetType::from_extension("txt"), AssetType::Unknown);
        assert_eq!(AssetType::from_extension(""), AssetType::Unknown);
    }

    #[test]
    fn test_asset_type_is_asset() {
        assert!(AssetType::Gltf.is_asset());
        assert!(AssetType::Glb.is_asset());
        assert!(AssetType::Png.is_asset());
        assert!(AssetType::Jpg.is_asset());
        assert!(AssetType::VibeScene.is_asset());
        assert!(!AssetType::Folder.is_asset());
        assert!(!AssetType::Unknown.is_asset());
    }

    #[test]
    fn test_asset_type_icon() {
        // Each asset type should have an icon
        assert!(!AssetType::Folder.icon().is_empty());
        assert!(!AssetType::Gltf.icon().is_empty());
        assert!(!AssetType::Glb.icon().is_empty());
        assert!(!AssetType::Png.icon().is_empty());
        assert!(!AssetType::Jpg.icon().is_empty());
        assert!(!AssetType::VibeScene.icon().is_empty());
        assert!(!AssetType::Unknown.icon().is_empty());
    }

    #[test]
    fn test_asset_type_display_name() {
        assert_eq!(AssetType::Folder.display_name(), "Folder");
        assert_eq!(AssetType::Gltf.display_name(), "GLTF Model");
        assert_eq!(AssetType::Glb.display_name(), "GLB Model");
        assert_eq!(AssetType::Png.display_name(), "PNG Image");
        assert_eq!(AssetType::Jpg.display_name(), "JPEG Image");
        assert_eq!(AssetType::VibeScene.display_name(), "Scene");
        assert_eq!(AssetType::Unknown.display_name(), "File");
    }

    #[test]
    fn test_asset_type_equality() {
        assert_eq!(AssetType::Gltf, AssetType::Gltf);
        assert_ne!(AssetType::Gltf, AssetType::Glb);
    }

    #[test]
    fn test_asset_type_hash() {
        use std::collections::HashMap;
        let mut map: HashMap<AssetType, &str> = HashMap::new();
        map.insert(AssetType::Gltf, "gltf");
        map.insert(AssetType::Png, "png");
        assert_eq!(map.get(&AssetType::Gltf), Some(&"gltf"));
    }

    // =========================================================================
    // AssetFilter tests
    // =========================================================================

    #[test]
    fn test_asset_filter_default() {
        let filter = AssetFilter::default();
        assert_eq!(filter, AssetFilter::All);
    }

    #[test]
    fn test_asset_filter_labels() {
        assert_eq!(AssetFilter::All.label(), "All");
        assert_eq!(AssetFilter::Meshes.label(), "Meshes");
        assert_eq!(AssetFilter::Textures.label(), "Textures");
        assert_eq!(AssetFilter::Scenes.label(), "Scenes");
        assert_eq!(AssetFilter::Other.label(), "Other");
    }

    #[test]
    fn test_asset_filter_matches() {
        // All filter matches everything
        assert!(AssetFilter::All.matches(AssetType::Gltf));
        assert!(AssetFilter::All.matches(AssetType::Png));
        assert!(AssetFilter::All.matches(AssetType::VibeScene));
        assert!(AssetFilter::All.matches(AssetType::Unknown));

        // Meshes filter
        assert!(AssetFilter::Meshes.matches(AssetType::Gltf));
        assert!(AssetFilter::Meshes.matches(AssetType::Glb));
        assert!(!AssetFilter::Meshes.matches(AssetType::Png));
        assert!(!AssetFilter::Meshes.matches(AssetType::VibeScene));

        // Textures filter
        assert!(AssetFilter::Textures.matches(AssetType::Png));
        assert!(AssetFilter::Textures.matches(AssetType::Jpg));
        assert!(!AssetFilter::Textures.matches(AssetType::Gltf));
        assert!(!AssetFilter::Textures.matches(AssetType::VibeScene));

        // Scenes filter
        assert!(AssetFilter::Scenes.matches(AssetType::VibeScene));
        assert!(!AssetFilter::Scenes.matches(AssetType::Gltf));
        assert!(!AssetFilter::Scenes.matches(AssetType::Png));

        // Other filter
        assert!(AssetFilter::Other.matches(AssetType::Unknown));
        assert!(!AssetFilter::Other.matches(AssetType::Gltf));
        assert!(!AssetFilter::Other.matches(AssetType::Png));
    }

    #[test]
    fn test_asset_filter_all_filters() {
        let filters = AssetFilter::all_filters();
        assert_eq!(filters.len(), 5);
        assert_eq!(filters[0], AssetFilter::All);
        assert_eq!(filters[1], AssetFilter::Meshes);
        assert_eq!(filters[2], AssetFilter::Textures);
        assert_eq!(filters[3], AssetFilter::Scenes);
        assert_eq!(filters[4], AssetFilter::Other);
    }

    // =========================================================================
    // AssetEntry tests
    // =========================================================================

    #[test]
    fn test_asset_entry_creation() {
        let entry = AssetEntry::new(1, PathBuf::from("/test/model.gltf"));
        assert_eq!(entry.id, 1);
        assert_eq!(entry.name, "model.gltf");
        assert_eq!(entry.asset_type, AssetType::Gltf);
        assert!(!entry.is_folder());
        assert!(!entry.expanded);
        assert!(entry.children.is_empty());
    }

    #[test]
    fn test_asset_entry_folder() {
        let entry = AssetEntry {
            id: 1,
            path: PathBuf::from("/test/folder"),
            name: "folder".to_string(),
            asset_type: AssetType::Folder,
            expanded: false,
            children: Vec::new(),
        };
        assert!(entry.is_folder());
        assert!(!entry.has_children());
    }

    #[test]
    fn test_asset_entry_with_children() {
        let child = AssetEntry::new(2, PathBuf::from("/test/folder/model.gltf"));
        let mut parent = AssetEntry {
            id: 1,
            path: PathBuf::from("/test/folder"),
            name: "folder".to_string(),
            asset_type: AssetType::Folder,
            expanded: false,
            children: Vec::new(),
        };
        parent.children.push(child);

        assert!(parent.is_folder());
        assert!(parent.has_children());
    }

    #[test]
    fn test_asset_entry_clone() {
        let entry = AssetEntry::new(1, PathBuf::from("/test/model.gltf"));
        let cloned = entry.clone();
        assert_eq!(cloned.id, entry.id);
        assert_eq!(cloned.name, entry.name);
    }

    #[test]
    fn test_asset_entry_unknown_name() {
        // Entry from path without valid filename
        let entry = AssetEntry::new(1, PathBuf::from("/"));
        // Should still work, might have empty or "Unknown" name
        assert!(!entry.name.is_empty() || entry.name == "Unknown");
    }

    #[test]
    fn test_asset_entry_relative_path() {
        let entry = AssetEntry::new(1, PathBuf::from("/root/models/player.gltf"));
        let relative = entry.relative_path(Path::new("/root"));
        assert_eq!(relative, "models/player.gltf");
    }

    // =========================================================================
    // AssetBrowser tests
    // =========================================================================

    #[test]
    fn test_asset_browser_new() {
        let browser = AssetBrowser::new("my_assets");
        assert_eq!(browser.root_path(), Path::new("my_assets"));
    }

    #[test]
    fn test_asset_browser_default() {
        let browser = AssetBrowser::default();
        assert_eq!(browser.root_path(), Path::new("assets"));
        assert!(browser.selected().is_none());
        assert!(browser.search_query().is_empty());
        assert_eq!(browser.active_filter(), AssetFilter::All);
    }

    #[test]
    fn test_asset_browser_with_row_height() {
        let browser = AssetBrowser::new("assets").with_row_height(30.0);
        assert_eq!(browser.row_height, 30.0);
    }

    #[test]
    fn test_asset_browser_with_indent() {
        let browser = AssetBrowser::new("assets").with_indent(25.0);
        assert_eq!(browser.indent, 25.0);
    }

    #[test]
    fn test_asset_browser_search() {
        let mut browser = AssetBrowser::new("test_assets");
        browser.set_search("model");
        assert_eq!(browser.search_query(), "model");
        browser.clear_search();
        assert!(browser.search_query().is_empty());
    }

    #[test]
    fn test_asset_browser_filter() {
        let mut browser = AssetBrowser::new("test_assets");
        assert_eq!(browser.active_filter(), AssetFilter::All);

        browser.set_asset_filter(AssetFilter::Meshes);
        assert_eq!(browser.active_filter(), AssetFilter::Meshes);

        browser.set_asset_filter(AssetFilter::Textures);
        assert_eq!(browser.active_filter(), AssetFilter::Textures);
    }

    #[test]
    fn test_asset_browser_is_filtering() {
        let mut browser = AssetBrowser::new("test_assets");
        assert!(!browser.is_filtering());

        browser.set_search("test");
        assert!(browser.is_filtering());

        browser.clear_search();
        assert!(!browser.is_filtering());

        browser.set_asset_filter(AssetFilter::Meshes);
        assert!(browser.is_filtering());

        browser.set_asset_filter(AssetFilter::All);
        assert!(!browser.is_filtering());
    }

    #[test]
    fn test_asset_browser_take_events() {
        let mut browser = AssetBrowser::new("assets");
        // Initially no events
        let events = browser.take_events();
        assert!(events.is_empty());
    }

    #[test]
    fn test_asset_browser_refresh() {
        let mut browser = AssetBrowser::new("assets");
        // Refresh should not panic even if directory doesn't exist
        browser.refresh();
    }

    #[test]
    fn test_asset_browser_search_events() {
        let mut browser = AssetBrowser::new("test_assets");
        browser.set_search("player");

        let events = browser.take_events();
        assert_eq!(events.len(), 1);
        match &events[0] {
            AssetBrowserEvent::SearchChanged(query) => {
                assert_eq!(query, "player");
            }
            _ => panic!("Expected SearchChanged event"),
        }
    }

    #[test]
    fn test_asset_browser_filter_events() {
        let mut browser = AssetBrowser::new("test_assets");
        browser.set_asset_filter(AssetFilter::Textures);

        let events = browser.take_events();
        assert_eq!(events.len(), 1);
        match &events[0] {
            AssetBrowserEvent::FilterChanged(filter) => {
                assert_eq!(*filter, AssetFilter::Textures);
            }
            _ => panic!("Expected FilterChanged event"),
        }
    }

    #[test]
    fn test_find_match_ranges() {
        // No matches
        let ranges = AssetBrowser::find_match_ranges("hello world", "xyz");
        assert!(ranges.is_empty());

        // Single match
        let ranges = AssetBrowser::find_match_ranges("hello world", "world");
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0], (6, 11));

        // Multiple matches
        let ranges = AssetBrowser::find_match_ranges("test_test_test", "test");
        assert_eq!(ranges.len(), 3);
        assert_eq!(ranges[0], (0, 4));
        assert_eq!(ranges[1], (5, 9));
        assert_eq!(ranges[2], (10, 14));

        // Case insensitive
        let ranges = AssetBrowser::find_match_ranges("Hello World", "hello");
        assert_eq!(ranges.len(), 1);
        assert_eq!(ranges[0], (0, 5));

        // Empty query
        let ranges = AssetBrowser::find_match_ranges("hello", "");
        assert!(ranges.is_empty());
    }

    // =========================================================================
    // AssetBrowserEvent tests
    // =========================================================================

    #[test]
    fn test_asset_browser_event_selected() {
        let event = AssetBrowserEvent::Selected(PathBuf::from("/test/model.gltf"), AssetType::Gltf);
        match event {
            AssetBrowserEvent::Selected(path, asset_type) => {
                assert_eq!(path, PathBuf::from("/test/model.gltf"));
                assert_eq!(asset_type, AssetType::Gltf);
            }
            _ => panic!("Expected Selected event"),
        }
    }

    #[test]
    fn test_asset_browser_event_opened() {
        let event =
            AssetBrowserEvent::Opened(PathBuf::from("/test/scene.vibe"), AssetType::VibeScene);
        match event {
            AssetBrowserEvent::Opened(path, asset_type) => {
                assert_eq!(path, PathBuf::from("/test/scene.vibe"));
                assert_eq!(asset_type, AssetType::VibeScene);
            }
            _ => panic!("Expected Opened event"),
        }
    }

    #[test]
    fn test_asset_browser_event_folder_expanded() {
        let event = AssetBrowserEvent::FolderExpanded(PathBuf::from("/test/folder"));
        match event {
            AssetBrowserEvent::FolderExpanded(path) => {
                assert_eq!(path, PathBuf::from("/test/folder"));
            }
            _ => panic!("Expected FolderExpanded event"),
        }
    }

    #[test]
    fn test_asset_browser_event_search_changed() {
        let event = AssetBrowserEvent::SearchChanged("player".to_string());
        match event {
            AssetBrowserEvent::SearchChanged(query) => {
                assert_eq!(query, "player");
            }
            _ => panic!("Expected SearchChanged event"),
        }
    }

    #[test]
    fn test_asset_browser_event_filter_changed() {
        let event = AssetBrowserEvent::FilterChanged(AssetFilter::Meshes);
        match event {
            AssetBrowserEvent::FilterChanged(filter) => {
                assert_eq!(filter, AssetFilter::Meshes);
            }
            _ => panic!("Expected FilterChanged event"),
        }
    }

    #[test]
    fn test_asset_browser_event_clone() {
        let event = AssetBrowserEvent::Selected(PathBuf::from("/test/model.gltf"), AssetType::Gltf);
        let cloned = event.clone();
        match cloned {
            AssetBrowserEvent::Selected(path, _) => {
                assert_eq!(path, PathBuf::from("/test/model.gltf"));
            }
            _ => panic!("Expected Selected event"),
        }
    }
}
