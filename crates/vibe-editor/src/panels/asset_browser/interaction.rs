//! Asset browser interaction handling.
//!
//! This module handles:
//! - Scroll state (vertical and horizontal)
//! - Scrollbar calculations and interactions
//! - Entry hit testing (finding which entry is at a position)
//! - Search text editing

use super::types::AssetEntry;
use vibe_ui::widget::Rect;

/// Scrollbar size in pixels.
pub const SCROLLBAR_SIZE: f32 = 12.0;

/// Minimum scrollbar thumb size in pixels.
pub const MIN_THUMB_SIZE: f32 = 20.0;

/// Scroll speed multiplier for mouse wheel.
pub const SCROLL_SPEED: f32 = 30.0;

/// Minimum distance (in pixels) mouse must move to start a drag.
pub const DRAG_THRESHOLD: f32 = 5.0;

/// Scroll state for the asset browser.
#[derive(Debug, Clone)]
pub struct ScrollState {
    /// Current vertical scroll offset in pixels.
    pub offset_y: f32,
    /// Current horizontal scroll offset in pixels.
    pub offset_x: f32,
    /// Whether the vertical scrollbar is being dragged.
    pub dragging_vscrollbar: bool,
    /// Y position when vertical scrollbar drag started.
    pub drag_start_y: f32,
    /// Vertical scroll offset when drag started.
    pub drag_start_scroll_y: f32,
    /// Whether the horizontal scrollbar is being dragged.
    pub dragging_hscrollbar: bool,
    /// X position when horizontal scrollbar drag started.
    pub drag_start_x: f32,
    /// Horizontal scroll offset when drag started.
    pub drag_start_scroll_x: f32,
}

impl Default for ScrollState {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollState {
    /// Creates a new scroll state at origin.
    pub fn new() -> Self {
        Self {
            offset_y: 0.0,
            offset_x: 0.0,
            dragging_vscrollbar: false,
            drag_start_y: 0.0,
            drag_start_scroll_y: 0.0,
            dragging_hscrollbar: false,
            drag_start_x: 0.0,
            drag_start_scroll_x: 0.0,
        }
    }

    /// Clamps the vertical scroll offset to valid range.
    pub fn clamp_vertical(&mut self, content_height: f32, visible_height: f32) {
        let max_scroll = (content_height - visible_height).max(0.0);
        self.offset_y = self.offset_y.clamp(0.0, max_scroll);
    }

    /// Clamps the horizontal scroll offset to valid range.
    pub fn clamp_horizontal(&mut self, content_width: f32, visible_width: f32) {
        let max_scroll = (content_width - visible_width).max(0.0);
        self.offset_x = self.offset_x.clamp(0.0, max_scroll);
    }

    /// Starts a vertical scrollbar drag.
    pub fn start_vertical_drag(&mut self, mouse_y: f32) {
        self.dragging_vscrollbar = true;
        self.drag_start_y = mouse_y;
        self.drag_start_scroll_y = self.offset_y;
    }

    /// Starts a horizontal scrollbar drag.
    pub fn start_horizontal_drag(&mut self, mouse_x: f32) {
        self.dragging_hscrollbar = true;
        self.drag_start_x = mouse_x;
        self.drag_start_scroll_x = self.offset_x;
    }

    /// Ends any active scrollbar drag.
    pub fn end_drag(&mut self) {
        self.dragging_vscrollbar = false;
        self.dragging_hscrollbar = false;
    }

    /// Returns true if any scrollbar is being dragged.
    pub fn is_dragging(&self) -> bool {
        self.dragging_vscrollbar || self.dragging_hscrollbar
    }
}

/// Determines scrollbar visibility without circular dependency.
///
/// # Arguments
/// * `content_height` - Total height of content
/// * `content_width` - Total width of content
/// * `available_height` - Available viewport height
/// * `available_width` - Available viewport width
///
/// # Returns
/// (`needs_vertical`, `needs_horizontal`) tuple.
pub fn scrollbar_visibility(
    content_height: f32,
    content_width: f32,
    available_height: f32,
    available_width: f32,
) -> (bool, bool) {
    // First pass: check without any scrollbars
    let needs_vscroll_base = content_height > available_height;
    let needs_hscroll_base = content_width > available_width;

    // Second pass: if one scrollbar is needed, check if the other is needed
    let needs_vscroll = if needs_hscroll_base {
        content_height > (available_height - SCROLLBAR_SIZE)
    } else {
        needs_vscroll_base
    };

    let needs_hscroll = if needs_vscroll {
        content_width > (available_width - SCROLLBAR_SIZE)
    } else {
        needs_hscroll_base
    };

    (needs_vscroll, needs_hscroll)
}

/// Calculates the vertical scrollbar track rectangle.
///
/// # Arguments
/// * `panel_rect` - The overall panel rectangle
/// * `header_height` - Height of the header area
/// * `visible_height` - Visible content height
pub fn vscrollbar_track_rect(panel_rect: Rect, header_height: f32, visible_height: f32) -> Rect {
    Rect::new(
        panel_rect.x + panel_rect.width - SCROLLBAR_SIZE,
        panel_rect.y + header_height,
        SCROLLBAR_SIZE,
        visible_height,
    )
}

/// Calculates the vertical scrollbar thumb rectangle.
///
/// # Arguments
/// * `track` - The scrollbar track rectangle
/// * `scroll_offset` - Current scroll offset
/// * `content_height` - Total content height
/// * `visible_height` - Visible viewport height
pub fn vscrollbar_thumb_rect(
    track: Rect,
    scroll_offset: f32,
    content_height: f32,
    visible_height: f32,
) -> Rect {
    let content_height = content_height.max(1.0);

    // Calculate thumb size proportional to visible/content ratio
    let thumb_ratio = (visible_height / content_height).min(1.0);
    let thumb_height = (thumb_ratio * track.height).max(MIN_THUMB_SIZE);

    // Calculate thumb position
    let max_scroll = (content_height - visible_height).max(0.0);
    let scroll_ratio = if max_scroll > 0.0 {
        scroll_offset / max_scroll
    } else {
        0.0
    };
    let thumb_travel = track.height - thumb_height;
    let thumb_y = track.y + scroll_ratio * thumb_travel;

    Rect::new(track.x, thumb_y, track.width, thumb_height)
}

/// Calculates the horizontal scrollbar track rectangle.
///
/// # Arguments
/// * `panel_rect` - The overall panel rectangle
/// * `needs_vscrollbar` - Whether vertical scrollbar is present
pub fn hscrollbar_track_rect(panel_rect: Rect, needs_vscrollbar: bool) -> Rect {
    let vscroll_width = if needs_vscrollbar {
        SCROLLBAR_SIZE
    } else {
        0.0
    };
    Rect::new(
        panel_rect.x,
        panel_rect.y + panel_rect.height - SCROLLBAR_SIZE,
        panel_rect.width - vscroll_width,
        SCROLLBAR_SIZE,
    )
}

/// Calculates the horizontal scrollbar thumb rectangle.
///
/// # Arguments
/// * `track` - The scrollbar track rectangle
/// * `scroll_offset` - Current horizontal scroll offset
/// * `content_width` - Total content width
/// * `visible_width` - Visible viewport width
pub fn hscrollbar_thumb_rect(
    track: Rect,
    scroll_offset: f32,
    content_width: f32,
    visible_width: f32,
) -> Rect {
    let content_width = content_width.max(1.0);

    // Calculate thumb size proportional to visible/content ratio
    let thumb_ratio = (visible_width / content_width).min(1.0);
    let thumb_width = (thumb_ratio * track.width).max(MIN_THUMB_SIZE);

    // Calculate thumb position
    let max_scroll = (content_width - visible_width).max(0.0);
    let scroll_ratio = if max_scroll > 0.0 {
        scroll_offset / max_scroll
    } else {
        0.0
    };
    let thumb_travel = track.width - thumb_width;
    let thumb_x = track.x + scroll_ratio * thumb_travel;

    Rect::new(thumb_x, track.y, thumb_width, track.height)
}

/// Handles vertical scrollbar thumb dragging.
///
/// # Arguments
/// * `scroll_state` - The scroll state to update
/// * `mouse_y` - Current mouse Y position
/// * `track` - The scrollbar track rectangle
/// * `thumb_height` - The scrollbar thumb height
/// * `content_height` - Total content height
/// * `visible_height` - Visible viewport height
pub fn handle_vscrollbar_drag(
    scroll_state: &mut ScrollState,
    mouse_y: f32,
    track: Rect,
    thumb_height: f32,
    content_height: f32,
    visible_height: f32,
) {
    let thumb_travel = track.height - thumb_height;
    let max_scroll = (content_height - visible_height).max(0.0);

    if thumb_travel > 0.0 {
        let delta_y = mouse_y - scroll_state.drag_start_y;
        let scroll_per_pixel = max_scroll / thumb_travel;
        scroll_state.offset_y = scroll_state.drag_start_scroll_y + delta_y * scroll_per_pixel;
        scroll_state.clamp_vertical(content_height, visible_height);
    }
}

/// Handles horizontal scrollbar thumb dragging.
///
/// # Arguments
/// * `scroll_state` - The scroll state to update
/// * `mouse_x` - Current mouse X position
/// * `track` - The scrollbar track rectangle
/// * `thumb_width` - The scrollbar thumb width
/// * `content_width` - Total content width
/// * `visible_width` - Visible viewport width
pub fn handle_hscrollbar_drag(
    scroll_state: &mut ScrollState,
    mouse_x: f32,
    track: Rect,
    thumb_width: f32,
    content_width: f32,
    visible_width: f32,
) {
    let thumb_travel = track.width - thumb_width;
    let max_scroll = (content_width - visible_width).max(0.0);

    if thumb_travel > 0.0 {
        let delta_x = mouse_x - scroll_state.drag_start_x;
        let scroll_per_pixel = max_scroll / thumb_travel;
        scroll_state.offset_x = scroll_state.drag_start_scroll_x + delta_x * scroll_per_pixel;
        scroll_state.clamp_horizontal(content_width, visible_width);
    }
}

/// Finds which entry is at the given Y position in tree mode.
///
/// # Arguments
/// * `entries` - The tree of asset entries
/// * `y` - Local Y position relative to content area
/// * `click_x` - X position for arrow hit testing
/// * `row_height` - Height of each row
/// * `indent` - Indentation per level
///
/// # Returns
/// Option of (`entry_id`, `depth`, `is_folder`, `is_on_arrow`).
pub fn entry_at_y(
    entries: &[AssetEntry],
    y: f32,
    click_x: f32,
    row_height: f32,
    indent: f32,
) -> Option<(u64, usize, bool, bool)> {
    let row = (y / row_height).floor() as usize;
    let mut current_row = 0;

    find_entry_at_row(entries, row, &mut current_row, 0, indent, click_x)
}

fn find_entry_at_row(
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
            let is_on_arrow = click_x >= arrow_start && click_x < arrow_end && entry.is_folder();
            return Some((entry.id, depth, entry.is_folder(), is_on_arrow));
        }
        *current += 1;

        if entry.expanded && !entry.children.is_empty() {
            if let Some(result) = find_entry_at_row(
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

/// Search text editing state.
#[derive(Debug, Clone, Default)]
pub struct SearchState {
    /// The search query text.
    pub query: String,
    /// Cursor position in the search text.
    pub cursor: usize,
    /// Whether the search box is focused.
    pub focused: bool,
}

impl SearchState {
    /// Creates a new empty search state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the search query and updates cursor position.
    pub fn set_query(&mut self, query: String) {
        self.cursor = query.len();
        self.query = query;
    }

    /// Clears the search query.
    pub fn clear(&mut self) {
        self.query.clear();
        self.cursor = 0;
    }

    /// Inserts a character at the cursor position.
    pub fn insert_char(&mut self, c: char) {
        self.query.insert(self.cursor, c);
        self.cursor += c.len_utf8();
    }

    /// Deletes the character before the cursor.
    pub fn delete_char(&mut self) {
        if self.cursor > 0 {
            let prev_char_boundary = self.query[..self.cursor]
                .char_indices()
                .next_back()
                .map_or(0, |(i, _)| i);
            self.query.remove(prev_char_boundary);
            self.cursor = prev_char_boundary;
        }
    }

    /// Returns true if the search is active (has non-empty query).
    pub fn is_active(&self) -> bool {
        !self.query.is_empty()
    }
}

/// Hover state for UI elements.
#[derive(Debug, Clone, Default)]
pub struct HoverState {
    /// Currently hovered row index in the content area.
    pub row: Option<usize>,
    /// Filter button hovered index (0-4 for the 5 filter buttons).
    pub filter_button: Option<usize>,
    /// Whether the search box is hovered.
    pub search_box: bool,
    /// Whether the clear button is hovered.
    pub clear_button: bool,
}

impl HoverState {
    /// Creates a new hover state with nothing hovered.
    pub fn new() -> Self {
        Self::default()
    }

    /// Clears all hover state.
    pub fn clear(&mut self) {
        self.row = None;
        self.filter_button = None;
        self.search_box = false;
        self.clear_button = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_scroll_state_default() {
        let state = ScrollState::new();
        assert_eq!(state.offset_y, 0.0);
        assert_eq!(state.offset_x, 0.0);
        assert!(!state.dragging_vscrollbar);
        assert!(!state.dragging_hscrollbar);
    }

    #[test]
    fn test_scroll_state_clamp_vertical() {
        let mut state = ScrollState::new();
        state.offset_y = 100.0;
        state.clamp_vertical(200.0, 150.0); // content=200, visible=150, max_scroll=50
        assert_eq!(state.offset_y, 50.0);

        state.offset_y = -10.0;
        state.clamp_vertical(200.0, 150.0);
        assert_eq!(state.offset_y, 0.0);
    }

    #[test]
    fn test_scroll_state_clamp_horizontal() {
        let mut state = ScrollState::new();
        state.offset_x = 100.0;
        state.clamp_horizontal(200.0, 150.0); // content=200, visible=150, max_scroll=50
        assert_eq!(state.offset_x, 50.0);

        state.offset_x = -10.0;
        state.clamp_horizontal(200.0, 150.0);
        assert_eq!(state.offset_x, 0.0);
    }

    #[test]
    fn test_scrollbar_visibility() {
        // No scrollbars needed
        let (v, h) = scrollbar_visibility(100.0, 100.0, 200.0, 200.0);
        assert!(!v);
        assert!(!h);

        // Only vertical needed
        let (v, h) = scrollbar_visibility(300.0, 100.0, 200.0, 200.0);
        assert!(v);
        assert!(!h);

        // Only horizontal needed
        let (v, h) = scrollbar_visibility(100.0, 300.0, 200.0, 200.0);
        assert!(!v);
        assert!(h);

        // Both needed
        let (v, h) = scrollbar_visibility(300.0, 300.0, 200.0, 200.0);
        assert!(v);
        assert!(h);
    }

    #[test]
    fn test_search_state_insert_delete() {
        let mut state = SearchState::new();
        state.insert_char('h');
        state.insert_char('i');
        assert_eq!(state.query, "hi");
        assert_eq!(state.cursor, 2);

        state.delete_char();
        assert_eq!(state.query, "h");
        assert_eq!(state.cursor, 1);
    }

    #[test]
    fn test_search_state_clear() {
        let mut state = SearchState::new();
        state.set_query("test".to_string());
        assert!(!state.query.is_empty());

        state.clear();
        assert!(state.query.is_empty());
        assert_eq!(state.cursor, 0);
    }

    #[test]
    fn test_hover_state_clear() {
        let mut state = HoverState {
            row: Some(5),
            filter_button: Some(2),
            search_box: true,
            clear_button: true,
        };
        state.clear();
        assert!(state.row.is_none());
        assert!(state.filter_button.is_none());
        assert!(!state.search_box);
        assert!(!state.clear_button);
    }

    #[test]
    fn test_entry_at_y_empty() {
        let entries: Vec<AssetEntry> = vec![];
        let result = entry_at_y(&entries, 10.0, 5.0, 22.0, 16.0);
        assert!(result.is_none());
    }

    #[test]
    fn test_entry_at_y_flat() {
        let entries = vec![
            AssetEntry::new(1, PathBuf::from("/test/a.gltf")),
            AssetEntry::new(2, PathBuf::from("/test/b.gltf")),
        ];
        // Row 0 (y=0..22)
        let result = entry_at_y(&entries, 10.0, 5.0, 22.0, 16.0);
        assert!(result.is_some());
        let (id, depth, is_folder, _) = result.expect("entry should exist");
        assert_eq!(id, 1);
        assert_eq!(depth, 0);
        assert!(!is_folder);

        // Row 1 (y=22..44)
        let result = entry_at_y(&entries, 30.0, 5.0, 22.0, 16.0);
        assert!(result.is_some());
        let (id, _, _, _) = result.expect("entry should exist");
        assert_eq!(id, 2);
    }
}
