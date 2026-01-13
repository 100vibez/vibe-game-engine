//! `TabControl` widget - a tabbed interface container.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, MouseButton, UiEvent};
use crate::handle::WidgetHandle;
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

/// Default height for the tab bar.
const DEFAULT_TAB_HEIGHT: f32 = 28.0;

/// Horizontal padding inside each tab.
const TAB_PADDING_H: f32 = 12.0;

/// Size of the close button.
const CLOSE_BUTTON_SIZE: f32 = 14.0;

/// Spacing between tab text and close button.
const CLOSE_BUTTON_SPACING: f32 = 6.0;

/// Scroll button width for tab overflow.
const SCROLL_BUTTON_WIDTH: f32 = 20.0;

/// Scroll amount per click.
const SCROLL_AMOUNT: f32 = 50.0;

/// A single tab within a `TabControl`.
#[derive(Debug, Clone)]
pub struct Tab {
    /// Unique identifier for this tab.
    pub id: String,
    /// Display title shown in the tab bar.
    pub title: String,
    /// Whether this tab can be closed.
    pub closable: bool,
    /// Handle to the content widget for this tab.
    pub content: WidgetHandle,
}

impl Tab {
    /// Creates a new tab.
    ///
    /// # Arguments
    ///
    /// * `id` - Unique identifier for the tab
    /// * `title` - Display title shown in the tab bar
    /// * `content` - Handle to the content widget
    pub fn new(id: impl Into<String>, title: impl Into<String>, content: WidgetHandle) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            closable: false,
            content,
        }
    }

    /// Creates a new closable tab.
    pub fn closable(
        id: impl Into<String>,
        title: impl Into<String>,
        content: WidgetHandle,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            closable: true,
            content,
        }
    }

    /// Sets whether this tab is closable.
    #[must_use]
    pub fn with_closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }
}

/// Event emitted when the active tab changes.
#[derive(Debug, Clone)]
pub struct TabChangedEvent {
    /// Index of the newly active tab.
    pub index: usize,
    /// ID of the newly active tab.
    pub id: String,
}

/// Event emitted when a tab is closed.
#[derive(Debug, Clone)]
pub struct TabClosedEvent {
    /// ID of the closed tab.
    pub id: String,
    /// Index of the closed tab (before removal).
    pub index: usize,
}

/// A tabbed interface container widget.
///
/// `TabControl` provides a tab bar at the top with clickable tabs,
/// and a content area below that shows the active tab's content.
///
/// # Example
///
/// ```ignore
/// let mut tab_control = TabControl::new()
///     .with_layout(LayoutStyle::new().flex_grow(1.0));
///
/// tab_control.add_tab("tab1", "First Tab", content1_handle, false);
/// tab_control.add_tab("tab2", "Second Tab", content2_handle, true);
/// tab_control.set_active_tab(0);
/// ```
pub struct TabControl {
    base: WidgetBase,

    /// The tabs in this control.
    tabs: Vec<Tab>,

    /// Index of the currently active tab.
    active_tab: Option<usize>,

    /// Height of the tab bar.
    tab_height: f32,

    /// Callback invoked when the active tab changes.
    on_tab_changed: Option<Box<dyn Fn(TabChangedEvent)>>,

    /// Callback invoked when a tab is closed.
    on_tab_closed: Option<Box<dyn Fn(TabClosedEvent)>>,

    /// Background color for the tab bar (None = use theme).
    pub tab_bar_background: Option<Color>,

    /// Background color for the content area (None = use theme).
    pub content_background: Option<Color>,

    /// Color for the active tab indicator.
    pub active_tab_indicator: Option<Color>,

    // Interaction state
    /// Index of the tab currently being hovered.
    hovered_tab: Option<usize>,

    /// Whether the close button of a tab is being hovered.
    hovered_close_button: Option<usize>,

    /// Horizontal scroll offset for the tab bar (for overflow).
    tab_scroll_offset: f32,

    /// Total width of all tabs (for overflow detection).
    total_tabs_width: f32,

    /// Whether the left scroll button is hovered.
    hover_scroll_left: bool,

    /// Whether the right scroll button is hovered.
    hover_scroll_right: bool,

    /// Pending tab changed event.
    pending_tab_changed: Option<TabChangedEvent>,

    /// Pending tab closed event.
    pending_tab_closed: Option<TabClosedEvent>,
}

impl TabControl {
    /// Creates a new empty tab control.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("TabControl"),
            tabs: Vec::new(),
            active_tab: None,
            tab_height: DEFAULT_TAB_HEIGHT,
            on_tab_changed: None,
            on_tab_closed: None,
            tab_bar_background: None,
            content_background: None,
            active_tab_indicator: None,
            hovered_tab: None,
            hovered_close_button: None,
            tab_scroll_offset: 0.0,
            total_tabs_width: 0.0,
            hover_scroll_left: false,
            hover_scroll_right: false,
            pending_tab_changed: None,
            pending_tab_closed: None,
        }
    }

    /// Sets the layout style.
    #[must_use]
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Sets the name for debugging.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.base.name = name.into();
        self
    }

    /// Sets the tab bar height.
    #[must_use]
    pub fn with_tab_height(mut self, height: f32) -> Self {
        self.tab_height = height;
        self
    }

    /// Sets the tab bar background color.
    #[must_use]
    pub fn with_tab_bar_background(mut self, color: Color) -> Self {
        self.tab_bar_background = Some(color);
        self
    }

    /// Sets the content area background color.
    #[must_use]
    pub fn with_content_background(mut self, color: Color) -> Self {
        self.content_background = Some(color);
        self
    }

    /// Sets the active tab indicator color.
    #[must_use]
    pub fn with_active_indicator(mut self, color: Color) -> Self {
        self.active_tab_indicator = Some(color);
        self
    }

    /// Sets the callback for when the active tab changes.
    pub fn with_on_tab_changed<F>(mut self, callback: F) -> Self
    where
        F: Fn(TabChangedEvent) + 'static,
    {
        self.on_tab_changed = Some(Box::new(callback));
        self
    }

    /// Sets the callback for when a tab is closed.
    pub fn with_on_tab_closed<F>(mut self, callback: F) -> Self
    where
        F: Fn(TabClosedEvent) + 'static,
    {
        self.on_tab_closed = Some(Box::new(callback));
        self
    }

    /// Adds a tab to the control.
    ///
    /// # Arguments
    ///
    /// * `id` - Unique identifier for the tab
    /// * `title` - Display title shown in the tab bar
    /// * `content` - Handle to the content widget
    /// * `closable` - Whether this tab can be closed
    ///
    /// # Returns
    ///
    /// The index of the newly added tab.
    pub fn add_tab(
        &mut self,
        id: impl Into<String>,
        title: impl Into<String>,
        content: WidgetHandle,
        closable: bool,
    ) -> usize {
        let tab = Tab {
            id: id.into(),
            title: title.into(),
            closable,
            content,
        };
        self.tabs.push(tab);
        let index = self.tabs.len() - 1;

        // Add content widget to children for layout/drawing
        if !self.base.children.contains(&content) {
            self.base.children.push(content);
        }

        // If this is the first tab, make it active
        if self.active_tab.is_none() {
            self.active_tab = Some(index);
        }

        log::debug!(
            "TabControl '{}': added tab '{}' at index {}",
            self.base.name,
            self.tabs[index].title,
            index
        );

        index
    }

    /// Removes a tab by ID.
    ///
    /// # Returns
    ///
    /// `true` if the tab was found and removed.
    pub fn remove_tab(&mut self, id: &str) -> bool {
        if let Some(index) = self.tabs.iter().position(|t| t.id == id) {
            self.remove_tab_at(index);
            true
        } else {
            false
        }
    }

    /// Removes a tab by index.
    ///
    /// # Panics
    ///
    /// Panics if the index is out of bounds.
    pub fn remove_tab_at(&mut self, index: usize) {
        if index >= self.tabs.len() {
            log::warn!(
                "TabControl '{}': attempted to remove tab at invalid index {}",
                self.base.name,
                index
            );
            return;
        }

        let removed = self.tabs.remove(index);
        log::debug!(
            "TabControl '{}': removed tab '{}' at index {}",
            self.base.name,
            removed.title,
            index
        );

        // Remove content from children
        self.base.children.retain(|&h| h != removed.content);

        // Adjust active tab
        if let Some(active) = self.active_tab {
            if index == active {
                // Active tab was removed, select an adjacent tab
                if self.tabs.is_empty() {
                    self.active_tab = None;
                } else if index >= self.tabs.len() {
                    self.active_tab = Some(self.tabs.len() - 1);
                } else {
                    self.active_tab = Some(index);
                }
            } else if index < active {
                // Removed tab was before active, shift active down
                self.active_tab = Some(active - 1);
            }
        }
    }

    /// Sets the active tab by index.
    ///
    /// # Returns
    ///
    /// `true` if the tab was found and activated.
    pub fn set_active_tab(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }

        if self.active_tab != Some(index) {
            self.active_tab = Some(index);
            log::debug!(
                "TabControl '{}': activated tab '{}' at index {}",
                self.base.name,
                self.tabs[index].title,
                index
            );

            // Queue the callback event
            self.pending_tab_changed = Some(TabChangedEvent {
                index,
                id: self.tabs[index].id.clone(),
            });
        }

        true
    }

    /// Sets the active tab by ID.
    ///
    /// # Returns
    ///
    /// `true` if the tab was found and activated.
    pub fn set_active_tab_by_id(&mut self, id: &str) -> bool {
        if let Some(index) = self.tabs.iter().position(|t| t.id == id) {
            self.set_active_tab(index)
        } else {
            false
        }
    }

    /// Returns the index of the active tab, if any.
    #[must_use]
    pub fn active_tab(&self) -> Option<usize> {
        self.active_tab
    }

    /// Returns the ID of the active tab, if any.
    #[must_use]
    pub fn active_tab_id(&self) -> Option<&str> {
        self.active_tab
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.id.as_str())
    }

    /// Returns the content handle for the active tab, if any.
    #[must_use]
    pub fn active_content(&self) -> Option<WidgetHandle> {
        self.active_tab
            .and_then(|i| self.tabs.get(i))
            .map(|t| t.content)
    }

    /// Returns the number of tabs.
    #[must_use]
    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    /// Returns a reference to a tab by index.
    #[must_use]
    pub fn tab(&self, index: usize) -> Option<&Tab> {
        self.tabs.get(index)
    }

    /// Returns a mutable reference to a tab by index.
    pub fn tab_mut(&mut self, index: usize) -> Option<&mut Tab> {
        self.tabs.get_mut(index)
    }

    /// Returns an iterator over the tabs.
    pub fn tabs(&self) -> impl Iterator<Item = &Tab> {
        self.tabs.iter()
    }

    /// Returns `true` if there was a tab change event pending.
    ///
    /// This clears the pending state.
    pub fn take_tab_changed_event(&mut self) -> Option<TabChangedEvent> {
        self.pending_tab_changed.take()
    }

    /// Returns `true` if there was a tab closed event pending.
    ///
    /// This clears the pending state.
    pub fn take_tab_closed_event(&mut self) -> Option<TabClosedEvent> {
        self.pending_tab_closed.take()
    }

    /// Returns the rectangle for the tab bar.
    fn tab_bar_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(rect.x, rect.y, rect.width, self.tab_height)
    }

    /// Returns the rectangle for the content area.
    #[must_use]
    pub fn content_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(
            rect.x,
            rect.y + self.tab_height,
            rect.width,
            (rect.height - self.tab_height).max(0.0),
        )
    }

    /// Calculates the width of a single tab.
    fn calc_tab_width(&self, tab: &Tab, font_size: f32) -> f32 {
        let _ = self; // Reserved for future tab style configuration
        let char_width = font_size * 0.6;
        let text_width = tab.title.len() as f32 * char_width;
        let close_width = if tab.closable {
            CLOSE_BUTTON_SIZE + CLOSE_BUTTON_SPACING
        } else {
            0.0
        };
        text_width + TAB_PADDING_H * 2.0 + close_width
    }

    /// Returns whether the tabs overflow the available space.
    fn tabs_overflow(&self) -> bool {
        let available_width = self.base.rect.width - SCROLL_BUTTON_WIDTH * 2.0;
        self.total_tabs_width > available_width
    }

    /// Returns the maximum scroll offset.
    fn max_scroll_offset(&self) -> f32 {
        let available_width = self.base.rect.width - SCROLL_BUTTON_WIDTH * 2.0;
        (self.total_tabs_width - available_width).max(0.0)
    }

    /// Returns the rectangle for the left scroll button.
    fn scroll_left_rect(&self) -> Rect {
        let bar = self.tab_bar_rect();
        Rect::new(bar.x, bar.y, SCROLL_BUTTON_WIDTH, bar.height)
    }

    /// Returns the rectangle for the right scroll button.
    fn scroll_right_rect(&self) -> Rect {
        let bar = self.tab_bar_rect();
        Rect::new(
            bar.x + bar.width - SCROLL_BUTTON_WIDTH,
            bar.y,
            SCROLL_BUTTON_WIDTH,
            bar.height,
        )
    }

    /// Returns the rectangle for a tab at the given index.
    fn tab_rect(&self, index: usize, font_size: f32) -> Rect {
        let bar = self.tab_bar_rect();
        let overflow = self.tabs_overflow();

        // Calculate starting X position
        let start_x = if overflow {
            bar.x + SCROLL_BUTTON_WIDTH - self.tab_scroll_offset
        } else {
            bar.x - self.tab_scroll_offset
        };

        let mut x = start_x;
        for (i, tab) in self.tabs.iter().enumerate() {
            let width = self.calc_tab_width(tab, font_size);
            if i == index {
                return Rect::new(x, bar.y, width, bar.height);
            }
            x += width;
        }

        Rect::ZERO
    }

    /// Returns the rectangle for a tab's close button.
    fn close_button_rect(&self, tab_rect: &Rect) -> Rect {
        let _ = self; // Reserved for future button size configuration
        let x = tab_rect.x + tab_rect.width - TAB_PADDING_H - CLOSE_BUTTON_SIZE;
        let y = tab_rect.y + (tab_rect.height - CLOSE_BUTTON_SIZE) * 0.5;
        Rect::new(x, y, CLOSE_BUTTON_SIZE, CLOSE_BUTTON_SIZE)
    }

    /// Clamps the scroll offset to valid range.
    fn clamp_scroll(&mut self) {
        let max = self.max_scroll_offset();
        self.tab_scroll_offset = self.tab_scroll_offset.clamp(0.0, max);
    }

    /// Scrolls to make a tab visible.
    pub fn scroll_to_tab(&mut self, index: usize, font_size: f32) {
        if index >= self.tabs.len() {
            return;
        }

        let bar = self.tab_bar_rect();
        let overflow = self.tabs_overflow();

        if !overflow {
            self.tab_scroll_offset = 0.0;
            return;
        }

        // Calculate tab position without scroll offset
        let mut tab_x = 0.0f32;
        for (i, tab) in self.tabs.iter().enumerate() {
            if i == index {
                break;
            }
            tab_x += self.calc_tab_width(tab, font_size);
        }

        let tab_width = self.calc_tab_width(&self.tabs[index], font_size);
        let visible_start = self.tab_scroll_offset;
        let visible_width = bar.width - SCROLL_BUTTON_WIDTH * 2.0;
        let visible_end = visible_start + visible_width;

        // Scroll left if tab is before visible area
        if tab_x < visible_start {
            self.tab_scroll_offset = tab_x;
        }
        // Scroll right if tab is after visible area
        else if tab_x + tab_width > visible_end {
            self.tab_scroll_offset = tab_x + tab_width - visible_width;
        }

        self.clamp_scroll();
    }
}

impl Default for TabControl {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for TabControl {
    impl_widget_base!(TabControl);

    fn measure(&self, ctx: &MeasureContext) -> Size {
        // TabControl expands to fill available space, but has minimum size
        let min_width = 100.0;
        let min_height = self.tab_height + 50.0;

        Size::new(
            ctx.available.width.max(min_width),
            ctx.available.height.max(min_height),
        )
    }

    fn child_bounds(&self, child: WidgetHandle) -> Option<Rect> {
        // Only the active tab's content gets the content area bounds
        if let Some(active_idx) = self.active_tab {
            if let Some(tab) = self.tabs.get(active_idx) {
                if tab.content == child {
                    return Some(self.content_rect());
                }
            }
        }

        // Non-active tab contents get zero bounds (hidden)
        for tab in &self.tabs {
            if tab.content == child {
                return Some(Rect::ZERO);
            }
        }

        None
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        // Update total width for overflow calculations
        let font_size = 13.0; // Default, ideally from theme

        match event {
            UiEvent::MouseMove { position } => {
                // Reset hover states
                self.hovered_tab = None;
                self.hovered_close_button = None;
                self.hover_scroll_left = false;
                self.hover_scroll_right = false;

                // Check if within tab bar
                let bar = self.tab_bar_rect();
                if !bar.contains(*position) {
                    return EventResponse::Ignored;
                }

                // Check scroll buttons if tabs overflow
                if self.tabs_overflow() {
                    let left_rect = self.scroll_left_rect();
                    let right_rect = self.scroll_right_rect();

                    if left_rect.contains(*position) {
                        self.hover_scroll_left = true;
                        return EventResponse::Handled;
                    }
                    if right_rect.contains(*position) {
                        self.hover_scroll_right = true;
                        return EventResponse::Handled;
                    }
                }

                // Check each tab
                for (i, tab) in self.tabs.iter().enumerate() {
                    let tab_rect = self.tab_rect(i, font_size);
                    if tab_rect.contains(*position) {
                        self.hovered_tab = Some(i);

                        // Check close button
                        if tab.closable {
                            let close_rect = self.close_button_rect(&tab_rect);
                            if close_rect.contains(*position) {
                                self.hovered_close_button = Some(i);
                            }
                        }
                        break;
                    }
                }

                EventResponse::Handled
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => {
                let bar = self.tab_bar_rect();
                if !bar.contains(*position) {
                    return EventResponse::Ignored;
                }

                // Check scroll buttons
                if self.tabs_overflow() {
                    let left_rect = self.scroll_left_rect();
                    let right_rect = self.scroll_right_rect();

                    if left_rect.contains(*position) {
                        self.tab_scroll_offset = (self.tab_scroll_offset - SCROLL_AMOUNT).max(0.0);
                        return EventResponse::Handled;
                    }
                    if right_rect.contains(*position) {
                        self.tab_scroll_offset =
                            (self.tab_scroll_offset + SCROLL_AMOUNT).min(self.max_scroll_offset());
                        return EventResponse::Handled;
                    }
                }

                // Check each tab
                for (i, tab) in self.tabs.iter().enumerate() {
                    let tab_rect = self.tab_rect(i, font_size);
                    if tab_rect.contains(*position) {
                        // Check close button first
                        if tab.closable {
                            let close_rect = self.close_button_rect(&tab_rect);
                            if close_rect.contains(*position) {
                                // Queue tab close event
                                self.pending_tab_closed = Some(TabClosedEvent {
                                    id: tab.id.clone(),
                                    index: i,
                                });

                                // Call the callback if set
                                if let Some(ref callback) = self.on_tab_closed {
                                    callback(TabClosedEvent {
                                        id: tab.id.clone(),
                                        index: i,
                                    });
                                }

                                // Remove the tab
                                self.remove_tab_at(i);
                                return EventResponse::Handled;
                            }
                        }

                        // Clicked on tab (not close button)
                        if self.set_active_tab(i) {
                            // Call the callback if set
                            if let Some(ref callback) = self.on_tab_changed {
                                if let Some(ref event) = self.pending_tab_changed {
                                    callback(event.clone());
                                }
                            }
                        }
                        return EventResponse::Handled;
                    }
                }

                EventResponse::Ignored
            }

            UiEvent::MouseWheel { delta, position } => {
                // Scroll tabs if hovering over tab bar
                let bar = self.tab_bar_rect();
                if bar.contains(*position) && self.tabs_overflow() {
                    // Horizontal scroll with wheel
                    self.tab_scroll_offset -= delta.y * 20.0;
                    self.clamp_scroll();
                    return EventResponse::Handled;
                }

                EventResponse::Ignored
            }

            UiEvent::FocusLost | UiEvent::HoverLeave => {
                self.hovered_tab = None;
                self.hovered_close_button = None;
                self.hover_scroll_left = false;
                self.hover_scroll_right = false;
                EventResponse::Ignored
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let theme = ctx.theme;
        let font_size = theme.font_size;

        // Calculate total tabs width for overflow detection
        let total_tabs_width: f32 = self
            .tabs
            .iter()
            .map(|t| self.calc_tab_width(t, font_size))
            .sum();

        // Update internally (note: this is const self, so we can't mutate)
        // In practice, update_total_width should be called during layout
        let overflow = total_tabs_width > rect.width - SCROLL_BUTTON_WIDTH * 2.0;

        // Colors
        let bar_bg = self.tab_bar_background.unwrap_or(theme.background);
        let content_bg = self
            .content_background
            .unwrap_or(theme.background_secondary);
        let active_indicator = self.active_tab_indicator.unwrap_or(theme.border_focus);

        // Draw tab bar background
        let bar_rect = self.tab_bar_rect();
        ctx.rect(bar_rect, bar_bg);

        // Draw content area background
        let content_rect = self.content_rect();
        ctx.rect(content_rect, content_bg);

        // Draw scroll buttons if overflow
        if overflow {
            let left_rect = self.scroll_left_rect();
            let right_rect = self.scroll_right_rect();

            // Left scroll button
            let left_color = if self.hover_scroll_left {
                theme.background_hover
            } else {
                theme.background_secondary
            };
            ctx.rect(left_rect, left_color);

            // Draw left arrow "<"
            let arrow_color = if self.tab_scroll_offset > 0.0 {
                theme.foreground
            } else {
                theme.foreground_disabled
            };
            ctx.text(
                "<",
                Vec2::new(
                    left_rect.x + (left_rect.width - font_size * 0.4) * 0.5,
                    left_rect.y + (left_rect.height - font_size) * 0.5,
                ),
                font_size,
                arrow_color,
            );

            // Right scroll button
            let right_color = if self.hover_scroll_right {
                theme.background_hover
            } else {
                theme.background_secondary
            };
            ctx.rect(right_rect, right_color);

            // Draw right arrow ">"
            let max_scroll = (total_tabs_width - (rect.width - SCROLL_BUTTON_WIDTH * 2.0)).max(0.0);
            let arrow_color = if self.tab_scroll_offset < max_scroll {
                theme.foreground
            } else {
                theme.foreground_disabled
            };
            ctx.text(
                ">",
                Vec2::new(
                    right_rect.x + (right_rect.width - font_size * 0.4) * 0.5,
                    right_rect.y + (right_rect.height - font_size) * 0.5,
                ),
                font_size,
                arrow_color,
            );

            // Push clip for tab area (between scroll buttons)
            let clip_rect = Rect::new(
                bar_rect.x + SCROLL_BUTTON_WIDTH,
                bar_rect.y,
                bar_rect.width - SCROLL_BUTTON_WIDTH * 2.0,
                bar_rect.height,
            );
            ctx.push_clip(clip_rect);
        }

        // Draw tabs
        let start_x = if overflow {
            bar_rect.x + SCROLL_BUTTON_WIDTH - self.tab_scroll_offset
        } else {
            bar_rect.x - self.tab_scroll_offset
        };

        let mut x = start_x;
        for (i, tab) in self.tabs.iter().enumerate() {
            let tab_width = self.calc_tab_width(tab, font_size);
            let tab_rect = Rect::new(x, bar_rect.y, tab_width, bar_rect.height);
            let is_active = self.active_tab == Some(i);
            let is_hovered = self.hovered_tab == Some(i);

            // Tab background
            let tab_bg = if is_active {
                content_bg // Active tab blends with content
            } else if is_hovered {
                theme.background_hover
            } else {
                bar_bg
            };
            ctx.rect(tab_rect, tab_bg);

            // Active tab indicator (bottom border)
            if is_active {
                let indicator_height = 2.0;
                let indicator_rect = Rect::new(
                    tab_rect.x,
                    tab_rect.y + tab_rect.height - indicator_height,
                    tab_rect.width,
                    indicator_height,
                );
                ctx.rect(indicator_rect, active_indicator);
            }

            // Tab text
            let text_color = if is_active {
                theme.foreground
            } else if is_hovered {
                theme.foreground
            } else {
                theme.foreground_secondary
            };

            let text_x = tab_rect.x + TAB_PADDING_H;
            let text_y = tab_rect.y + (tab_rect.height - font_size) * 0.5;
            ctx.text(&tab.title, Vec2::new(text_x, text_y), font_size, text_color);

            // Close button
            if tab.closable {
                let close_rect = self.close_button_rect(&tab_rect);
                let is_close_hovered = self.hovered_close_button == Some(i);

                // Close button background on hover
                if is_close_hovered {
                    ctx.rounded_rect(close_rect, theme.error.with_alpha(0.2), 2.0);
                }

                // Draw X
                let x_color = if is_close_hovered {
                    theme.error
                } else {
                    theme.foreground_secondary
                };

                // Draw X as text (simple approach)
                let x_font_size = CLOSE_BUTTON_SIZE * 0.8;
                ctx.text(
                    "x",
                    Vec2::new(
                        close_rect.x + (close_rect.width - x_font_size * 0.5) * 0.5,
                        close_rect.y + (close_rect.height - x_font_size) * 0.5,
                    ),
                    x_font_size,
                    x_color,
                );
            }

            // Tab separator
            if !is_active && self.active_tab != Some(i + 1) {
                let sep_x = tab_rect.x + tab_rect.width - 0.5;
                let sep_rect = Rect::new(sep_x, tab_rect.y + 4.0, 1.0, tab_rect.height - 8.0);
                ctx.rect(sep_rect, theme.border);
            }

            x += tab_width;
        }

        // Pop clip if we pushed one
        if overflow {
            ctx.pop_clip();
        }

        // Draw border between tab bar and content
        let border_rect = Rect::new(rect.x, bar_rect.y + bar_rect.height - 1.0, rect.width, 1.0);
        ctx.rect(border_rect, theme.border);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_control_new_is_empty() {
        let tc = TabControl::new();
        assert_eq!(tc.tab_count(), 0);
        assert!(tc.active_tab().is_none());
    }

    #[test]
    fn tab_control_add_tab_sets_first_active() {
        let mut tc = TabControl::new();
        let handle = WidgetHandle::new();

        tc.add_tab("tab1", "First", handle, false);
        assert_eq!(tc.tab_count(), 1);
        assert_eq!(tc.active_tab(), Some(0));
    }

    #[test]
    fn tab_control_add_multiple_tabs() {
        let mut tc = TabControl::new();

        tc.add_tab("tab1", "First", WidgetHandle::new(), false);
        tc.add_tab("tab2", "Second", WidgetHandle::new(), true);
        tc.add_tab("tab3", "Third", WidgetHandle::new(), false);

        assert_eq!(tc.tab_count(), 3);
        assert_eq!(tc.active_tab(), Some(0));
    }

    #[test]
    fn tab_control_set_active_tab() {
        let mut tc = TabControl::new();
        tc.add_tab("tab1", "First", WidgetHandle::new(), false);
        tc.add_tab("tab2", "Second", WidgetHandle::new(), false);
        tc.add_tab("tab3", "Third", WidgetHandle::new(), false);

        assert!(tc.set_active_tab(1));
        assert_eq!(tc.active_tab(), Some(1));
        assert_eq!(tc.active_tab_id(), Some("tab2"));

        assert!(tc.set_active_tab(2));
        assert_eq!(tc.active_tab(), Some(2));
        assert_eq!(tc.active_tab_id(), Some("tab3"));
    }

    #[test]
    fn tab_control_set_active_tab_invalid() {
        let mut tc = TabControl::new();
        tc.add_tab("tab1", "First", WidgetHandle::new(), false);

        assert!(!tc.set_active_tab(5));
        assert_eq!(tc.active_tab(), Some(0)); // Unchanged
    }

    #[test]
    fn tab_control_set_active_by_id() {
        let mut tc = TabControl::new();
        tc.add_tab("tab1", "First", WidgetHandle::new(), false);
        tc.add_tab("tab2", "Second", WidgetHandle::new(), false);

        assert!(tc.set_active_tab_by_id("tab2"));
        assert_eq!(tc.active_tab(), Some(1));

        assert!(!tc.set_active_tab_by_id("nonexistent"));
    }

    #[test]
    fn tab_control_remove_tab() {
        let mut tc = TabControl::new();
        tc.add_tab("tab1", "First", WidgetHandle::new(), false);
        tc.add_tab("tab2", "Second", WidgetHandle::new(), false);
        tc.add_tab("tab3", "Third", WidgetHandle::new(), false);

        tc.set_active_tab(1);

        assert!(tc.remove_tab("tab2"));
        assert_eq!(tc.tab_count(), 2);
        // Active tab should shift to adjacent
        assert_eq!(tc.active_tab(), Some(1));
        assert_eq!(tc.active_tab_id(), Some("tab3"));
    }

    #[test]
    fn tab_control_remove_active_tab() {
        let mut tc = TabControl::new();
        tc.add_tab("tab1", "First", WidgetHandle::new(), false);
        tc.add_tab("tab2", "Second", WidgetHandle::new(), false);

        tc.set_active_tab(0);
        tc.remove_tab_at(0);

        assert_eq!(tc.tab_count(), 1);
        assert_eq!(tc.active_tab(), Some(0));
        assert_eq!(tc.active_tab_id(), Some("tab2"));
    }

    #[test]
    fn tab_control_remove_last_tab() {
        let mut tc = TabControl::new();
        tc.add_tab("tab1", "First", WidgetHandle::new(), false);

        tc.remove_tab_at(0);

        assert_eq!(tc.tab_count(), 0);
        assert!(tc.active_tab().is_none());
    }

    #[test]
    fn tab_control_tab_access() {
        let mut tc = TabControl::new();
        tc.add_tab("tab1", "First", WidgetHandle::new(), false);
        tc.add_tab("tab2", "Second", WidgetHandle::new(), true);

        assert_eq!(tc.tab(0).map(|t| &t.title), Some(&"First".to_string()));
        assert_eq!(tc.tab(1).map(|t| t.closable), Some(true));
        assert!(tc.tab(5).is_none());

        // Modify via tab_mut
        if let Some(tab) = tc.tab_mut(0) {
            tab.title = "Modified".to_string();
        }
        assert_eq!(tc.tab(0).map(|t| &t.title), Some(&"Modified".to_string()));
    }

    #[test]
    fn tab_control_pending_events() {
        let mut tc = TabControl::new();
        tc.add_tab("tab1", "First", WidgetHandle::new(), false);
        tc.add_tab("tab2", "Second", WidgetHandle::new(), false);

        tc.set_active_tab(1);

        let event = tc.take_tab_changed_event();
        assert!(event.is_some());
        assert_eq!(event.as_ref().unwrap().index, 1);
        assert_eq!(event.as_ref().unwrap().id, "tab2");

        // Second call should return None
        assert!(tc.take_tab_changed_event().is_none());
    }

    #[test]
    fn tab_struct_creation() {
        let handle = WidgetHandle::new();

        let tab1 = Tab::new("id1", "Title", handle);
        assert_eq!(tab1.id, "id1");
        assert_eq!(tab1.title, "Title");
        assert!(!tab1.closable);

        let tab2 = Tab::closable("id2", "Closable", handle);
        assert!(tab2.closable);

        let tab3 = Tab::new("id3", "Title", handle).with_closable(true);
        assert!(tab3.closable);
    }

    #[test]
    fn tab_control_content_rect() {
        let mut tc = TabControl::new();
        tc.base.rect = Rect::new(10.0, 20.0, 400.0, 300.0);

        let content = tc.content_rect();
        assert_eq!(content.x, 10.0);
        assert_eq!(content.y, 20.0 + DEFAULT_TAB_HEIGHT);
        assert_eq!(content.width, 400.0);
        assert_eq!(content.height, 300.0 - DEFAULT_TAB_HEIGHT);
    }
}
