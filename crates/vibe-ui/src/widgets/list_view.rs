//! ListView widget - a virtualized scrollable list for efficient rendering of large datasets.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, KeyCode, MouseButton, UiEvent};
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

/// Scrollbar width in pixels.
const SCROLLBAR_WIDTH: f32 = 12.0;

/// Minimum scrollbar thumb size in pixels.
const MIN_THUMB_SIZE: f32 = 20.0;

/// Default item height in pixels.
const DEFAULT_ITEM_HEIGHT: f32 = 24.0;

/// Scroll speed multiplier for mouse wheel.
const SCROLL_SPEED: f32 = 30.0;

/// An item in the ListView.
#[derive(Debug, Clone)]
pub struct ListViewItem {
    /// Unique identifier for this item.
    pub id: String,
    /// Display label for this item.
    pub label: String,
    /// Optional icon identifier (for custom rendering).
    pub icon: Option<String>,
    /// Custom user data (as a string for simplicity).
    pub user_data: Option<String>,
}

impl ListViewItem {
    /// Creates a new list view item with the given ID and label.
    ///
    /// # Arguments
    ///
    /// * `id` - Unique identifier for this item
    /// * `label` - Display label for this item
    ///
    /// # Example
    ///
    /// ```ignore
    /// let item = ListViewItem::new("item_1", "First Item");
    /// ```
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            user_data: None,
        }
    }

    /// Sets an optional icon identifier.
    pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Sets optional user data.
    pub fn with_user_data(mut self, data: impl Into<String>) -> Self {
        self.user_data = Some(data.into());
        self
    }
}

/// Event emitted when list selection changes.
#[derive(Debug, Clone)]
pub enum ListViewEvent {
    /// An item was selected.
    Selected {
        /// The index of the selected item.
        index: usize,
        /// The ID of the selected item.
        id: String,
    },
    /// An item was clicked (may fire multiple times on same item).
    Clicked {
        /// The index of the clicked item.
        index: usize,
        /// The ID of the clicked item.
        id: String,
    },
    /// An item was double-clicked.
    DoubleClicked {
        /// The index of the double-clicked item.
        index: usize,
        /// The ID of the double-clicked item.
        id: String,
    },
}

/// A virtualized list view widget.
///
/// ListView renders only visible items for efficient handling of large lists.
/// It supports single selection, hover highlighting, and scroll position tracking.
///
/// # Example
///
/// ```ignore
/// let items = vec![
///     ListViewItem::new("1", "Item 1"),
///     ListViewItem::new("2", "Item 2"),
///     ListViewItem::new("3", "Item 3"),
/// ];
///
/// let list = ListView::new()
///     .with_items(items)
///     .with_item_height(28.0)
///     .with_layout(LayoutStyle::new().width_px(200.0).height_px(300.0));
/// ```
pub struct ListView {
    base: WidgetBase,

    /// The list items.
    items: Vec<ListViewItem>,

    /// Currently selected item index (single selection).
    selected_index: Option<usize>,

    /// Current scroll offset (Y).
    scroll_offset: f32,

    /// Fixed item height for virtualization (all items have same height).
    item_height: f32,

    /// Pending events to be consumed.
    pending_events: Vec<ListViewEvent>,

    /// Custom text color.
    pub text_color: Option<Color>,

    /// Custom selection background color.
    pub selection_color: Option<Color>,

    /// Custom hover background color.
    pub hover_color: Option<Color>,

    /// Custom scrollbar track color.
    pub scrollbar_track_color: Option<Color>,

    /// Custom scrollbar thumb color.
    pub scrollbar_thumb_color: Option<Color>,

    /// Whether to show scrollbar only when needed.
    pub auto_hide_scrollbar: bool,

    /// Whether to allow keyboard navigation.
    pub keyboard_navigation: bool,

    // Internal state
    /// Currently hovered item index.
    hovered_index: Option<usize>,

    /// Whether the scrollbar thumb is being dragged.
    dragging_scrollbar: bool,

    /// Mouse position when drag started.
    drag_start_y: f32,

    /// Scroll position when drag started.
    drag_start_scroll: f32,

    /// Whether mouse is hovering over scrollbar.
    hover_scrollbar: bool,

    /// Last click time for double-click detection (in frames for simplicity).
    last_click_index: Option<usize>,

    /// Frame counter for double-click detection.
    last_click_frame: u32,

    /// Current frame counter.
    frame_counter: u32,
}

impl ListView {
    /// Creates a new empty ListView widget.
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("ListView").with_focusable(true),
            items: Vec::new(),
            selected_index: None,
            scroll_offset: 0.0,
            item_height: DEFAULT_ITEM_HEIGHT,
            pending_events: Vec::new(),
            text_color: None,
            selection_color: None,
            hover_color: None,
            scrollbar_track_color: None,
            scrollbar_thumb_color: None,
            auto_hide_scrollbar: true,
            keyboard_navigation: true,
            hovered_index: None,
            dragging_scrollbar: false,
            drag_start_y: 0.0,
            drag_start_scroll: 0.0,
            hover_scrollbar: false,
            last_click_index: None,
            last_click_frame: 0,
            frame_counter: 0,
        }
    }

    /// Sets the layout style.
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Sets the name for debugging.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.base.name = name.into();
        self
    }

    /// Sets the list items.
    pub fn with_items(mut self, items: Vec<ListViewItem>) -> Self {
        self.items = items;
        self.clamp_scroll();
        self
    }

    /// Sets a single item height (all items have same height for virtualization).
    pub fn with_item_height(mut self, height: f32) -> Self {
        self.item_height = height;
        self
    }

    /// Sets the text color.
    pub fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Sets the selection background color.
    pub fn with_selection_color(mut self, color: Color) -> Self {
        self.selection_color = Some(color);
        self
    }

    /// Sets the hover background color.
    pub fn with_hover_color(mut self, color: Color) -> Self {
        self.hover_color = Some(color);
        self
    }

    /// Sets the scrollbar track color.
    pub fn with_track_color(mut self, color: Color) -> Self {
        self.scrollbar_track_color = Some(color);
        self
    }

    /// Sets the scrollbar thumb color.
    pub fn with_thumb_color(mut self, color: Color) -> Self {
        self.scrollbar_thumb_color = Some(color);
        self
    }

    /// Sets whether the scrollbar should auto-hide when not needed.
    pub fn with_auto_hide_scrollbar(mut self, auto_hide: bool) -> Self {
        self.auto_hide_scrollbar = auto_hide;
        self
    }

    /// Sets whether keyboard navigation is enabled.
    pub fn with_keyboard_navigation(mut self, enabled: bool) -> Self {
        self.keyboard_navigation = enabled;
        self
    }

    /// Returns a reference to the items.
    pub fn items(&self) -> &[ListViewItem] {
        &self.items
    }

    /// Sets the list items, replacing existing ones.
    pub fn set_items(&mut self, items: Vec<ListViewItem>) {
        self.items = items;
        // Reset selection if it's now out of bounds
        if let Some(index) = self.selected_index {
            if index >= self.items.len() {
                self.selected_index = None;
            }
        }
        self.clamp_scroll();
    }

    /// Clears all items.
    pub fn clear_items(&mut self) {
        self.items.clear();
        self.selected_index = None;
        self.scroll_offset = 0.0;
    }

    /// Adds an item to the list.
    pub fn add_item(&mut self, item: ListViewItem) {
        self.items.push(item);
    }

    /// Removes an item by index.
    pub fn remove_item(&mut self, index: usize) -> Option<ListViewItem> {
        if index < self.items.len() {
            let item = self.items.remove(index);
            // Adjust selection if needed
            if let Some(sel) = self.selected_index {
                if sel == index {
                    self.selected_index = None;
                } else if sel > index {
                    self.selected_index = Some(sel - 1);
                }
            }
            self.clamp_scroll();
            Some(item)
        } else {
            None
        }
    }

    /// Returns the currently selected index.
    pub fn selected_index(&self) -> Option<usize> {
        self.selected_index
    }

    /// Returns the currently selected item.
    pub fn selected_item(&self) -> Option<&ListViewItem> {
        self.selected_index.and_then(|i| self.items.get(i))
    }

    /// Sets the selected index.
    ///
    /// If the index is out of bounds, selection is cleared.
    pub fn set_selected_index(&mut self, index: Option<usize>) {
        if let Some(i) = index {
            if i < self.items.len() {
                let changed = self.selected_index != Some(i);
                self.selected_index = Some(i);
                if changed {
                    self.pending_events.push(ListViewEvent::Selected {
                        index: i,
                        id: self.items[i].id.clone(),
                    });
                }
                // Ensure selected item is visible
                self.scroll_to_index(i);
            } else {
                self.selected_index = None;
            }
        } else {
            self.selected_index = None;
        }
    }

    /// Selects an item by ID.
    pub fn select_by_id(&mut self, id: &str) {
        if let Some(index) = self.items.iter().position(|item| item.id == id) {
            self.set_selected_index(Some(index));
        }
    }

    /// Returns the current scroll offset.
    pub fn scroll_offset(&self) -> f32 {
        self.scroll_offset
    }

    /// Sets the scroll offset.
    pub fn set_scroll_offset(&mut self, offset: f32) {
        self.scroll_offset = offset;
        self.clamp_scroll();
    }

    /// Scrolls to make the item at the given index visible.
    pub fn scroll_to_index(&mut self, index: usize) {
        let item_top = index as f32 * self.item_height;
        let item_bottom = item_top + self.item_height;
        let visible_height = self.visible_height();

        if item_top < self.scroll_offset {
            // Item is above visible area
            self.scroll_offset = item_top;
        } else if item_bottom > self.scroll_offset + visible_height {
            // Item is below visible area
            self.scroll_offset = item_bottom - visible_height;
        }

        self.clamp_scroll();
    }

    /// Scrolls to the top of the list.
    pub fn scroll_to_top(&mut self) {
        self.scroll_offset = 0.0;
    }

    /// Scrolls to the bottom of the list.
    pub fn scroll_to_bottom(&mut self) {
        self.scroll_offset = self.max_scroll();
    }

    /// Drains and returns pending events.
    pub fn take_events(&mut self) -> Vec<ListViewEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// Returns `true` if there are pending events.
    pub fn has_events(&self) -> bool {
        !self.pending_events.is_empty()
    }

    /// Returns the item height.
    pub fn item_height(&self) -> f32 {
        self.item_height
    }

    /// Returns the number of items.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Returns `true` if the list is empty.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Increments the frame counter (call once per frame for double-click detection).
    pub fn tick(&mut self) {
        self.frame_counter = self.frame_counter.wrapping_add(1);
    }

    // --- Private helpers ---

    /// Returns the total content height.
    fn content_height(&self) -> f32 {
        self.items.len() as f32 * self.item_height
    }

    /// Returns the visible height (viewport height minus scrollbar if present).
    fn visible_height(&self) -> f32 {
        self.base.rect.height
    }

    /// Returns the visible width (viewport width minus scrollbar if needed).
    fn visible_width(&self) -> f32 {
        let scrollbar_offset = if self.needs_scrollbar() {
            SCROLLBAR_WIDTH
        } else {
            0.0
        };
        (self.base.rect.width - scrollbar_offset).max(0.0)
    }

    /// Returns the maximum scroll offset.
    fn max_scroll(&self) -> f32 {
        (self.content_height() - self.visible_height()).max(0.0)
    }

    /// Returns whether a scrollbar is needed.
    fn needs_scrollbar(&self) -> bool {
        if self.auto_hide_scrollbar {
            self.content_height() > self.base.rect.height
        } else {
            true
        }
    }

    /// Clamps the scroll offset to valid range.
    fn clamp_scroll(&mut self) {
        self.scroll_offset = self.scroll_offset.clamp(0.0, self.max_scroll());
    }

    /// Returns the range of visible item indices (start, end exclusive).
    fn visible_range(&self) -> (usize, usize) {
        if self.items.is_empty() {
            return (0, 0);
        }

        let first_visible = (self.scroll_offset / self.item_height).floor() as usize;
        let visible_count = (self.visible_height() / self.item_height).ceil() as usize + 1; // +1 for partial items

        let start = first_visible.min(self.items.len());
        let end = (first_visible + visible_count).min(self.items.len());

        (start, end)
    }

    /// Returns the rectangle for the scrollbar track.
    fn scrollbar_track_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(
            rect.x + rect.width - SCROLLBAR_WIDTH,
            rect.y,
            SCROLLBAR_WIDTH,
            rect.height,
        )
    }

    /// Returns the rectangle for the scrollbar thumb.
    fn scrollbar_thumb_rect(&self) -> Rect {
        let track = self.scrollbar_track_rect();
        let visible_height = self.visible_height();
        let content_height = self.content_height().max(1.0);

        // Calculate thumb size proportional to visible/content ratio
        let thumb_ratio = (visible_height / content_height).min(1.0);
        let thumb_height = (thumb_ratio * track.height).max(MIN_THUMB_SIZE);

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

    /// Returns the item index at the given Y position (relative to widget).
    fn item_at_y(&self, y: f32) -> Option<usize> {
        let local_y = y + self.scroll_offset;
        let index = (local_y / self.item_height).floor() as usize;

        if index < self.items.len() {
            Some(index)
        } else {
            None
        }
    }

    /// Handles mouse wheel scrolling.
    fn handle_scroll(&mut self, delta: Vec2) {
        if delta.y != 0.0 {
            self.scroll_offset -= delta.y * SCROLL_SPEED;
            self.clamp_scroll();
        }
    }

    /// Handles scrollbar thumb drag.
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

    /// Selects the next item (down).
    fn select_next(&mut self) {
        if self.items.is_empty() {
            return;
        }

        let new_index = match self.selected_index {
            Some(i) => (i + 1).min(self.items.len() - 1),
            None => 0,
        };

        self.set_selected_index(Some(new_index));
    }

    /// Selects the previous item (up).
    fn select_previous(&mut self) {
        if self.items.is_empty() {
            return;
        }

        let new_index = match self.selected_index {
            Some(i) => i.saturating_sub(1),
            None => 0,
        };

        self.set_selected_index(Some(new_index));
    }

    /// Selects item one page down.
    fn select_page_down(&mut self) {
        if self.items.is_empty() {
            return;
        }

        let page_size = (self.visible_height() / self.item_height).floor() as usize;
        let new_index = match self.selected_index {
            Some(i) => (i + page_size).min(self.items.len() - 1),
            None => page_size.min(self.items.len() - 1),
        };

        self.set_selected_index(Some(new_index));
    }

    /// Selects item one page up.
    fn select_page_up(&mut self) {
        if self.items.is_empty() {
            return;
        }

        let page_size = (self.visible_height() / self.item_height).floor() as usize;
        let new_index = match self.selected_index {
            Some(i) => i.saturating_sub(page_size),
            None => 0,
        };

        self.set_selected_index(Some(new_index));
    }

    /// Selects the first item.
    fn select_first(&mut self) {
        if !self.items.is_empty() {
            self.set_selected_index(Some(0));
        }
    }

    /// Selects the last item.
    fn select_last(&mut self) {
        if !self.items.is_empty() {
            self.set_selected_index(Some(self.items.len() - 1));
        }
    }
}

impl Default for ListView {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for ListView {
    impl_widget_base!(ListView);

    fn measure(&self, _ctx: &MeasureContext) -> Size {
        // Default size based on content, but typically constrained by layout
        let width = 200.0 + SCROLLBAR_WIDTH;
        let height = self.content_height().min(400.0); // Cap at 400px by default
        Size::new(width, height)
    }

    fn handle_event(&mut self, ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseWheel { delta, position } => {
                // Only handle if mouse is within our bounds
                if self.base.rect.contains(*position) {
                    self.handle_scroll(*delta);
                    EventResponse::Handled
                } else {
                    EventResponse::Ignored
                }
            }

            UiEvent::MouseMove { position } => {
                let rect = self.base.rect;

                // Handle scrollbar drag
                if self.dragging_scrollbar {
                    self.handle_scrollbar_drag(position.y);
                    return EventResponse::Handled;
                }

                // Check if within bounds
                if !rect.contains(*position) {
                    self.hovered_index = None;
                    self.hover_scrollbar = false;
                    return EventResponse::Ignored;
                }

                // Check scrollbar hover
                if self.needs_scrollbar() {
                    let thumb = self.scrollbar_thumb_rect();
                    self.hover_scrollbar = thumb.contains(*position);
                }

                // Check item hover (only in content area)
                let content_rect = Rect::new(rect.x, rect.y, self.visible_width(), rect.height);
                if content_rect.contains(*position) {
                    let local_y = position.y - rect.y;
                    self.hovered_index = self.item_at_y(local_y);
                } else {
                    self.hovered_index = None;
                }

                EventResponse::Handled
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state,
                position,
                modifiers: _,
            } => {
                let rect = self.base.rect;

                match state {
                    ButtonState::Pressed => {
                        // Check scrollbar click
                        if self.needs_scrollbar() {
                            let thumb = self.scrollbar_thumb_rect();
                            if thumb.contains(*position) {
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
                                    // Page up
                                    self.scroll_offset -= visible_height;
                                } else {
                                    // Page down
                                    self.scroll_offset += visible_height;
                                }
                                self.clamp_scroll();
                                return EventResponse::Handled;
                            }
                        }

                        // Check content area click
                        let content_rect =
                            Rect::new(rect.x, rect.y, self.visible_width(), rect.height);
                        if content_rect.contains(*position) {
                            let local_y = position.y - rect.y;
                            if let Some(index) = self.item_at_y(local_y) {
                                // Check for double-click
                                let is_double_click = self.last_click_index == Some(index)
                                    && self.frame_counter.wrapping_sub(self.last_click_frame) < 30;

                                if is_double_click {
                                    self.pending_events.push(ListViewEvent::DoubleClicked {
                                        index,
                                        id: self.items[index].id.clone(),
                                    });
                                    self.last_click_index = None;
                                } else {
                                    // Single click
                                    self.pending_events.push(ListViewEvent::Clicked {
                                        index,
                                        id: self.items[index].id.clone(),
                                    });

                                    // Update selection
                                    if self.selected_index != Some(index) {
                                        self.selected_index = Some(index);
                                        self.pending_events.push(ListViewEvent::Selected {
                                            index,
                                            id: self.items[index].id.clone(),
                                        });
                                    }

                                    self.last_click_index = Some(index);
                                    self.last_click_frame = self.frame_counter;
                                }

                                return EventResponse::Handled;
                            }
                        }

                        EventResponse::Ignored
                    }

                    ButtonState::Released => {
                        if self.dragging_scrollbar {
                            self.dragging_scrollbar = false;
                            EventResponse::Handled
                        } else {
                            EventResponse::Ignored
                        }
                    }
                }
            }

            UiEvent::KeyDown { key, .. } => {
                if !self.keyboard_navigation || !ctx.has_focus() {
                    return EventResponse::Ignored;
                }

                match key {
                    KeyCode::Down => {
                        self.select_next();
                        EventResponse::Handled
                    }
                    KeyCode::Up => {
                        self.select_previous();
                        EventResponse::Handled
                    }
                    KeyCode::PageDown => {
                        self.select_page_down();
                        EventResponse::Handled
                    }
                    KeyCode::PageUp => {
                        self.select_page_up();
                        EventResponse::Handled
                    }
                    KeyCode::Home => {
                        self.select_first();
                        EventResponse::Handled
                    }
                    KeyCode::End => {
                        self.select_last();
                        EventResponse::Handled
                    }
                    _ => EventResponse::Ignored,
                }
            }

            UiEvent::FocusLost => {
                self.dragging_scrollbar = false;
                self.hovered_index = None;
                self.hover_scrollbar = false;
                EventResponse::Ignored
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let theme = ctx.theme;

        // Draw background
        ctx.rect(rect, theme.background_secondary);

        // Get colors from theme or custom
        let text_color = self.text_color.unwrap_or(theme.foreground);
        let selection_color = self.selection_color.unwrap_or(theme.accent.with_alpha(0.3));
        let hover_color = self.hover_color.unwrap_or(theme.background_hover);
        let track_color = self
            .scrollbar_track_color
            .unwrap_or(theme.background_secondary);
        let thumb_color = self.scrollbar_thumb_color.unwrap_or(theme.border);
        let thumb_hover_color = theme.foreground_secondary;
        let thumb_drag_color = theme.foreground;
        let font_size = theme.font_size;

        // Calculate content area
        let content_width = self.visible_width();
        let content_rect = Rect::new(rect.x, rect.y, content_width, rect.height);

        // Push clip for content area
        ctx.push_clip(content_rect);

        // Draw only visible items (virtualization)
        let (start, end) = self.visible_range();

        for index in start..end {
            let item = &self.items[index];

            // Calculate item position
            let item_y = rect.y + (index as f32 * self.item_height) - self.scroll_offset;
            let item_rect = Rect::new(rect.x, item_y, content_width, self.item_height);

            // Draw selection background
            if self.selected_index == Some(index) {
                ctx.rect(item_rect, selection_color);
            } else if self.hovered_index == Some(index) {
                ctx.rect(item_rect, hover_color);
            }

            // Draw item label
            let text_x = rect.x + theme.spacing_sm;
            let text_y = item_y + (self.item_height - font_size) * 0.5;
            ctx.text(
                &item.label,
                Vec2::new(text_x, text_y),
                font_size,
                text_color,
            );
        }

        // Pop clip
        ctx.pop_clip();

        // Draw scrollbar
        if self.needs_scrollbar() {
            let track = self.scrollbar_track_rect();
            let thumb = self.scrollbar_thumb_rect();

            // Draw track
            ctx.rounded_rect(track, track_color, theme.border_radius_small);

            // Draw thumb with state-based color
            let color = if self.dragging_scrollbar {
                thumb_drag_color
            } else if self.hover_scrollbar {
                thumb_hover_color
            } else {
                thumb_color
            };

            // Inset thumb slightly from track edges
            let thumb_inset = Rect::new(
                thumb.x + 2.0,
                thumb.y + 2.0,
                thumb.width - 4.0,
                thumb.height - 4.0,
            );
            ctx.rounded_rect(thumb_inset, color, theme.border_radius_small);
        }

        // Draw border
        ctx.rect_outline(rect, theme.border, theme.border_width);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_view_creation() {
        let list = ListView::new();
        assert!(list.items().is_empty());
        assert!(list.selected_index().is_none());
        assert_eq!(list.scroll_offset(), 0.0);
    }

    #[test]
    fn list_view_with_items() {
        let items = vec![
            ListViewItem::new("1", "Item 1"),
            ListViewItem::new("2", "Item 2"),
            ListViewItem::new("3", "Item 3"),
        ];

        let list = ListView::new().with_items(items);

        assert_eq!(list.len(), 3);
        assert!(!list.is_empty());
        assert_eq!(list.items()[0].label, "Item 1");
        assert_eq!(list.items()[1].id, "2");
    }

    #[test]
    fn list_view_selection() {
        let items = vec![
            ListViewItem::new("a", "Alpha"),
            ListViewItem::new("b", "Beta"),
            ListViewItem::new("c", "Gamma"),
        ];

        let mut list = ListView::new().with_items(items);

        // Initially no selection
        assert!(list.selected_index().is_none());
        assert!(list.selected_item().is_none());

        // Select by index
        list.set_selected_index(Some(1));
        assert_eq!(list.selected_index(), Some(1));
        assert_eq!(list.selected_item().unwrap().label, "Beta");

        // Select by ID
        list.select_by_id("c");
        assert_eq!(list.selected_index(), Some(2));
        assert_eq!(list.selected_item().unwrap().id, "c");

        // Clear selection
        list.set_selected_index(None);
        assert!(list.selected_index().is_none());
    }

    #[test]
    fn list_view_selection_out_of_bounds() {
        let items = vec![ListViewItem::new("1", "Item 1")];
        let mut list = ListView::new().with_items(items);

        // Setting out-of-bounds index should be ignored
        list.set_selected_index(Some(100));
        assert!(list.selected_index().is_none());
    }

    #[test]
    fn list_view_add_remove_items() {
        let mut list = ListView::new();

        list.add_item(ListViewItem::new("1", "First"));
        list.add_item(ListViewItem::new("2", "Second"));
        assert_eq!(list.len(), 2);

        // Remove first item
        let removed = list.remove_item(0);
        assert!(removed.is_some());
        assert_eq!(removed.unwrap().label, "First");
        assert_eq!(list.len(), 1);
        assert_eq!(list.items()[0].label, "Second");
    }

    #[test]
    fn list_view_selection_adjustment_on_remove() {
        let items = vec![
            ListViewItem::new("1", "First"),
            ListViewItem::new("2", "Second"),
            ListViewItem::new("3", "Third"),
        ];

        let mut list = ListView::new().with_items(items);

        // Select the third item
        list.set_selected_index(Some(2));
        assert_eq!(list.selected_index(), Some(2));

        // Remove first item - selection should adjust
        list.remove_item(0);
        assert_eq!(list.selected_index(), Some(1));

        // Now select the first item and remove it
        list.set_selected_index(Some(0));
        list.remove_item(0);
        assert!(list.selected_index().is_none());
    }

    #[test]
    fn list_view_clear() {
        let items = vec![
            ListViewItem::new("1", "First"),
            ListViewItem::new("2", "Second"),
        ];

        let mut list = ListView::new().with_items(items);
        list.set_selected_index(Some(1));
        list.set_scroll_offset(10.0);

        list.clear_items();

        assert!(list.is_empty());
        assert!(list.selected_index().is_none());
        assert_eq!(list.scroll_offset(), 0.0);
    }

    #[test]
    fn list_view_scroll_clamping() {
        let items: Vec<_> = (0..100)
            .map(|i| ListViewItem::new(format!("{}", i), format!("Item {}", i)))
            .collect();

        let mut list = ListView::new().with_items(items).with_item_height(20.0);

        // Set a fixed rect
        list.base.rect = Rect::new(0.0, 0.0, 200.0, 100.0);

        // Try to scroll past content
        list.set_scroll_offset(10000.0);
        assert!(list.scroll_offset() <= list.content_height() - list.visible_height());

        // Try negative scroll
        list.set_scroll_offset(-100.0);
        assert_eq!(list.scroll_offset(), 0.0);
    }

    #[test]
    fn list_view_visible_range() {
        let items: Vec<_> = (0..100)
            .map(|i| ListViewItem::new(format!("{}", i), format!("Item {}", i)))
            .collect();

        let mut list = ListView::new().with_items(items).with_item_height(20.0);
        list.base.rect = Rect::new(0.0, 0.0, 200.0, 100.0); // 5 items visible

        // At top
        list.set_scroll_offset(0.0);
        let (start, end) = list.visible_range();
        assert_eq!(start, 0);
        assert!(end <= 7); // 5 visible + partial items

        // Scrolled down
        list.set_scroll_offset(200.0); // 10 items scrolled
        let (start, end) = list.visible_range();
        assert_eq!(start, 10);
        assert!(end <= 17);
    }

    #[test]
    fn list_view_events() {
        let items = vec![
            ListViewItem::new("a", "Alpha"),
            ListViewItem::new("b", "Beta"),
        ];

        let mut list = ListView::new().with_items(items);

        // Selection should generate event
        list.set_selected_index(Some(0));
        let events = list.take_events();
        assert_eq!(events.len(), 1);

        match &events[0] {
            ListViewEvent::Selected { index, id } => {
                assert_eq!(*index, 0);
                assert_eq!(id, "a");
            }
            _ => panic!("Expected Selected event"),
        }

        // Selecting same item again should not generate event
        list.set_selected_index(Some(0));
        assert!(list.take_events().is_empty());
    }

    #[test]
    fn list_view_item_with_optional_fields() {
        let item = ListViewItem::new("test", "Test Item")
            .with_icon("folder")
            .with_user_data("custom data");

        assert_eq!(item.id, "test");
        assert_eq!(item.label, "Test Item");
        assert_eq!(item.icon, Some("folder".to_string()));
        assert_eq!(item.user_data, Some("custom data".to_string()));
    }

    #[test]
    fn list_view_keyboard_navigation_helpers() {
        let items: Vec<_> = (0..10)
            .map(|i| ListViewItem::new(format!("{}", i), format!("Item {}", i)))
            .collect();

        let mut list = ListView::new().with_items(items).with_item_height(20.0);
        list.base.rect = Rect::new(0.0, 0.0, 200.0, 60.0); // 3 items visible

        // Select first
        list.select_first();
        assert_eq!(list.selected_index(), Some(0));

        // Select next
        list.select_next();
        assert_eq!(list.selected_index(), Some(1));

        // Select previous
        list.select_previous();
        assert_eq!(list.selected_index(), Some(0));

        // Select last
        list.select_last();
        assert_eq!(list.selected_index(), Some(9));

        // Select previous from last
        list.select_previous();
        assert_eq!(list.selected_index(), Some(8));

        // Select next at end should stay at end
        list.select_last();
        list.select_next();
        assert_eq!(list.selected_index(), Some(9));
    }

    #[test]
    fn list_view_empty_operations() {
        let mut list = ListView::new();

        // Operations on empty list should not panic
        list.select_first();
        list.select_last();
        list.select_next();
        list.select_previous();
        list.scroll_to_top();
        list.scroll_to_bottom();

        assert!(list.selected_index().is_none());
        assert_eq!(list.visible_range(), (0, 0));
    }

    #[test]
    fn list_view_content_height() {
        let items: Vec<_> = (0..50)
            .map(|i| ListViewItem::new(format!("{}", i), format!("Item {}", i)))
            .collect();

        let list = ListView::new().with_items(items).with_item_height(25.0);

        assert_eq!(list.content_height(), 50.0 * 25.0);
    }

    #[test]
    fn list_view_scroll_to_index() {
        let items: Vec<_> = (0..100)
            .map(|i| ListViewItem::new(format!("{}", i), format!("Item {}", i)))
            .collect();

        let mut list = ListView::new().with_items(items).with_item_height(20.0);
        list.base.rect = Rect::new(0.0, 0.0, 200.0, 100.0); // 5 items visible

        // Scroll to item 50 (should be at bottom of visible area)
        list.scroll_to_index(50);
        assert!(list.scroll_offset() > 0.0);

        // Item 50 should now be visible
        let (start, end) = list.visible_range();
        assert!(start <= 50 && 50 < end);
    }
}
