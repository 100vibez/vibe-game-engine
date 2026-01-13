//! Console/Log panel for the Vibe Editor.
//!
//! Displays engine logs, errors, and warnings with filtering and auto-scroll support.

#![allow(dead_code)]

use glam::Vec2;

use vibe_ui::draw::DrawContext;
use vibe_ui::event::{ButtonState, EventResponse, MouseButton, UiEvent};
use vibe_ui::layout::LayoutStyle;
use vibe_ui::theme::Color;
use vibe_ui::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

/// Log level for console messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogLevel {
    /// Debug messages (gray).
    Debug,
    /// Informational messages (white).
    Info,
    /// Warning messages (yellow).
    Warn,
    /// Error messages (red).
    Error,
}

impl LogLevel {
    /// Returns the display name for this log level.
    pub fn display_name(&self) -> &'static str {
        match self {
            LogLevel::Debug => "DEBUG",
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }

    /// Returns the color for this log level.
    pub fn color(&self) -> Color {
        match self {
            LogLevel::Debug => Color::from_rgb8(128, 128, 128), // Gray
            LogLevel::Info => Color::from_rgb8(240, 240, 240),  // White
            LogLevel::Warn => Color::from_rgb8(255, 204, 0),    // Yellow
            LogLevel::Error => Color::from_rgb8(255, 80, 80),   // Red
        }
    }

    /// Returns the short prefix for this log level.
    pub fn prefix(&self) -> &'static str {
        match self {
            LogLevel::Debug => "DBG",
            LogLevel::Info => "INF",
            LogLevel::Warn => "WRN",
            LogLevel::Error => "ERR",
        }
    }
}

impl std::fmt::Display for LogLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.display_name())
    }
}

/// A single log message entry.
#[derive(Debug, Clone)]
pub struct LogMessage {
    /// The severity level of this message.
    pub level: LogLevel,
    /// The log message content.
    pub message: String,
    /// Formatted timestamp (e.g., "12:34:56").
    pub timestamp: String,
}

impl LogMessage {
    /// Creates a new log message with the current timestamp.
    pub fn new(level: LogLevel, message: impl Into<String>) -> Self {
        let now = std::time::SystemTime::now();
        let timestamp = Self::format_timestamp(now);
        Self {
            level,
            message: message.into(),
            timestamp,
        }
    }

    /// Creates a new log message with a custom timestamp.
    pub fn with_timestamp(
        level: LogLevel,
        message: impl Into<String>,
        timestamp: impl Into<String>,
    ) -> Self {
        Self {
            level,
            message: message.into(),
            timestamp: timestamp.into(),
        }
    }

    /// Formats a timestamp to HH:MM:SS format.
    fn format_timestamp(time: std::time::SystemTime) -> String {
        use std::time::UNIX_EPOCH;
        let duration = time.duration_since(UNIX_EPOCH).unwrap_or_default();
        let total_seconds = duration.as_secs();
        let hours = (total_seconds / 3600) % 24;
        let minutes = (total_seconds % 3600) / 60;
        let seconds = total_seconds % 60;
        format!("{:02}:{:02}:{:02}", hours, minutes, seconds)
    }
}

/// Events emitted by the console panel.
#[derive(Debug, Clone)]
pub enum ConsolePanelEvent {
    /// The console was cleared.
    Clear,
    /// The filter was changed.
    FilterChanged(Option<LogLevel>),
    /// A message was clicked.
    MessageClicked(usize),
}

/// Filter button state for the toolbar.
#[derive(Debug, Clone, Copy, PartialEq)]
enum FilterButton {
    All,
    Info,
    Warn,
    Error,
}

impl FilterButton {
    fn label(&self) -> &'static str {
        match self {
            FilterButton::All => "All",
            FilterButton::Info => "Info",
            FilterButton::Warn => "Warn",
            FilterButton::Error => "Error",
        }
    }

    #[allow(clippy::wrong_self_convention)]
    fn to_filter(&self) -> Option<LogLevel> {
        match self {
            FilterButton::All => None,
            FilterButton::Info => Some(LogLevel::Info),
            FilterButton::Warn => Some(LogLevel::Warn),
            FilterButton::Error => Some(LogLevel::Error),
        }
    }
}

/// Console/Log panel widget.
///
/// Displays log messages with timestamps, filtering, and auto-scroll support.
///
/// # Example
///
/// ```ignore
/// let mut console = ConsolePanel::new();
/// console.add_message(LogLevel::Info, "Application started");
/// console.add_message(LogLevel::Warn, "Asset not found: player.png");
/// console.add_message(LogLevel::Error, "Failed to load shader");
/// ```
pub struct ConsolePanel {
    base: WidgetBase,

    /// Log messages.
    messages: Vec<LogMessage>,

    /// Current filter (None = show all).
    filter: Option<LogLevel>,

    /// Whether to auto-scroll to the bottom when new messages arrive.
    auto_scroll: bool,

    /// Current scroll offset (in pixels).
    scroll_offset: f32,

    /// Maximum number of messages to keep (prevents memory growth).
    max_messages: usize,

    /// Row height in pixels.
    row_height: f32,

    /// Toolbar height in pixels.
    toolbar_height: f32,

    /// Pending events to be consumed.
    pending_events: Vec<ConsolePanelEvent>,

    /// Currently hovered row index (in filtered list).
    hovered_row: Option<usize>,

    /// Currently selected row index (in filtered list).
    selected_row: Option<usize>,

    /// Cached filtered indices.
    filtered_indices: Vec<usize>,

    /// Whether the filter cache is dirty.
    filter_dirty: bool,

    /// Hovered toolbar button index.
    hovered_button: Option<usize>,

    /// Whether vertical scrollbar is being dragged.
    dragging_scrollbar: bool,

    /// Y position when scrollbar drag started.
    drag_start_y: f32,

    /// Scroll offset when drag started.
    drag_start_scroll: f32,

    /// Custom text color.
    pub text_color: Option<Color>,

    /// Custom background color.
    pub background_color: Option<Color>,

    /// Custom selection color.
    pub selection_color: Option<Color>,

    /// Custom hover color.
    pub hover_color: Option<Color>,
}

impl ConsolePanel {
    /// Scrollbar width in pixels.
    const SCROLLBAR_WIDTH: f32 = 12.0;

    /// Minimum scrollbar thumb size.
    const MIN_THUMB_SIZE: f32 = 20.0;

    /// Button width in toolbar.
    const BUTTON_WIDTH: f32 = 50.0;

    /// Button padding.
    const BUTTON_PADDING: f32 = 4.0;

    /// Creates a new console panel.
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("ConsolePanel").with_focusable(true),
            messages: Vec::new(),
            filter: None,
            auto_scroll: true,
            scroll_offset: 0.0,
            max_messages: 10000,
            row_height: 20.0,
            toolbar_height: 28.0,
            pending_events: Vec::new(),
            hovered_row: None,
            selected_row: None,
            filtered_indices: Vec::new(),
            filter_dirty: true,
            hovered_button: None,
            dragging_scrollbar: false,
            drag_start_y: 0.0,
            drag_start_scroll: 0.0,
            text_color: None,
            background_color: None,
            selection_color: None,
            hover_color: None,
        }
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

    /// Sets the maximum number of messages to keep.
    pub fn with_max_messages(mut self, max: usize) -> Self {
        self.max_messages = max;
        self
    }

    /// Sets whether auto-scroll is enabled.
    pub fn with_auto_scroll(mut self, enabled: bool) -> Self {
        self.auto_scroll = enabled;
        self
    }

    /// Sets a custom text color.
    pub fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Sets a custom background color.
    pub fn with_background_color(mut self, color: Color) -> Self {
        self.background_color = Some(color);
        self
    }

    /// Sets a custom selection color.
    pub fn with_selection_color(mut self, color: Color) -> Self {
        self.selection_color = Some(color);
        self
    }

    /// Sets a custom hover color.
    pub fn with_hover_color(mut self, color: Color) -> Self {
        self.hover_color = Some(color);
        self
    }

    /// Adds a log message.
    pub fn add_message(&mut self, level: LogLevel, message: impl Into<String>) {
        let msg = LogMessage::new(level, message);
        self.messages.push(msg);
        self.filter_dirty = true;

        // Trim old messages if we exceed the limit
        if self.messages.len() > self.max_messages {
            let excess = self.messages.len() - self.max_messages;
            self.messages.drain(0..excess);
            self.filter_dirty = true;
        }

        // Auto-scroll to bottom
        if self.auto_scroll {
            self.scroll_to_bottom();
        }
    }

    /// Adds a debug message.
    pub fn debug(&mut self, message: impl Into<String>) {
        self.add_message(LogLevel::Debug, message);
    }

    /// Adds an info message.
    pub fn info(&mut self, message: impl Into<String>) {
        self.add_message(LogLevel::Info, message);
    }

    /// Adds a warning message.
    pub fn warn(&mut self, message: impl Into<String>) {
        self.add_message(LogLevel::Warn, message);
    }

    /// Adds an error message.
    pub fn error(&mut self, message: impl Into<String>) {
        self.add_message(LogLevel::Error, message);
    }

    /// Clears all messages.
    pub fn clear(&mut self) {
        self.messages.clear();
        self.filtered_indices.clear();
        self.filter_dirty = true;
        self.scroll_offset = 0.0;
        self.selected_row = None;
        self.hovered_row = None;
        self.pending_events.push(ConsolePanelEvent::Clear);
    }

    /// Sets the current filter.
    pub fn set_filter(&mut self, filter: Option<LogLevel>) {
        if self.filter != filter {
            self.filter = filter;
            self.filter_dirty = true;
            self.scroll_offset = 0.0;
            self.selected_row = None;
            self.pending_events
                .push(ConsolePanelEvent::FilterChanged(filter));
        }
    }

    /// Returns the current filter.
    pub fn filter(&self) -> Option<LogLevel> {
        self.filter
    }

    /// Returns the number of messages.
    pub fn message_count(&self) -> usize {
        self.messages.len()
    }

    /// Returns the number of filtered (visible) messages.
    pub fn visible_message_count(&self) -> usize {
        self.ensure_filter_updated();
        self.filtered_indices.len()
    }

    /// Returns all messages.
    pub fn messages(&self) -> &[LogMessage] {
        &self.messages
    }

    /// Returns the selected message index, if any.
    pub fn selected(&self) -> Option<usize> {
        self.selected_row
    }

    /// Drains and returns pending events.
    pub fn take_events(&mut self) -> Vec<ConsolePanelEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// Returns true if there are pending events.
    pub fn has_events(&self) -> bool {
        !self.pending_events.is_empty()
    }

    /// Enables or disables auto-scroll.
    pub fn set_auto_scroll(&mut self, enabled: bool) {
        self.auto_scroll = enabled;
    }

    /// Returns whether auto-scroll is enabled.
    pub fn is_auto_scroll_enabled(&self) -> bool {
        self.auto_scroll
    }

    /// Scrolls to the top.
    pub fn scroll_to_top(&mut self) {
        self.scroll_offset = 0.0;
    }

    /// Scrolls to the bottom.
    pub fn scroll_to_bottom(&mut self) {
        self.ensure_filter_updated();
        let content_height = self.filtered_indices.len() as f32 * self.row_height;
        let visible_height = self.visible_height();
        self.scroll_offset = (content_height - visible_height).max(0.0);
    }

    /// Returns the visible height for messages (excluding toolbar).
    fn visible_height(&self) -> f32 {
        (self.base.rect.height - self.toolbar_height).max(0.0)
    }

    /// Returns the content height.
    fn content_height(&self) -> f32 {
        self.ensure_filter_updated();
        self.filtered_indices.len() as f32 * self.row_height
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
        self.content_height() > self.visible_height()
    }

    /// Ensures the filtered indices are up to date.
    fn ensure_filter_updated(&self) {
        let _ = self; // Placeholder for interior mutability pattern
                      // Since this is called from immutable context, we use interior mutability pattern
                      // by making the update happen in update_filter which is called before drawing.
    }

    /// Updates the filtered indices.
    fn update_filter(&mut self) {
        if !self.filter_dirty {
            return;
        }

        self.filtered_indices.clear();

        match self.filter {
            None => {
                // Show all messages
                self.filtered_indices = (0..self.messages.len()).collect();
            }
            Some(level) => {
                // Filter by level
                for (i, msg) in self.messages.iter().enumerate() {
                    if msg.level == level {
                        self.filtered_indices.push(i);
                    }
                }
            }
        }

        self.filter_dirty = false;
    }

    /// Returns the toolbar button rectangles.
    fn toolbar_button_rects(&self) -> Vec<Rect> {
        let rect = self.base.rect;
        let buttons = [
            FilterButton::All,
            FilterButton::Info,
            FilterButton::Warn,
            FilterButton::Error,
        ];

        // Clear button first, then filter buttons
        let mut rects = Vec::with_capacity(buttons.len() + 1);

        // Clear button
        let clear_x = rect.x + Self::BUTTON_PADDING;
        let button_y = rect.y + (self.toolbar_height - 20.0) * 0.5;
        rects.push(Rect::new(clear_x, button_y, Self::BUTTON_WIDTH, 20.0));

        // Filter buttons
        let mut x = clear_x + Self::BUTTON_WIDTH + Self::BUTTON_PADDING * 2.0;
        for _ in buttons.iter() {
            rects.push(Rect::new(x, button_y, Self::BUTTON_WIDTH, 20.0));
            x += Self::BUTTON_WIDTH + Self::BUTTON_PADDING;
        }

        rects
    }

    /// Returns the message area rectangle.
    fn message_area_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(
            rect.x,
            rect.y + self.toolbar_height,
            rect.width
                - if self.needs_scrollbar() {
                    Self::SCROLLBAR_WIDTH
                } else {
                    0.0
                },
            self.visible_height(),
        )
    }

    /// Returns the scrollbar track rectangle.
    fn scrollbar_track_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(
            rect.x + rect.width - Self::SCROLLBAR_WIDTH,
            rect.y + self.toolbar_height,
            Self::SCROLLBAR_WIDTH,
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

    /// Finds the row index at the given Y position in the message area.
    fn row_at_y(&self, y: f32) -> Option<usize> {
        let msg_rect = self.message_area_rect();
        if y < msg_rect.y || y >= msg_rect.y + msg_rect.height {
            return None;
        }

        let local_y = y - msg_rect.y + self.scroll_offset;
        let row = (local_y / self.row_height).floor() as usize;

        if row < self.filtered_indices.len() {
            Some(row)
        } else {
            None
        }
    }

    /// Handles scrollbar drag.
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
}

impl Default for ConsolePanel {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for ConsolePanel {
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
        // Default size - actual size is determined by layout
        Size::new(400.0, 200.0)
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        // Ensure filter is updated
        self.update_filter();

        match event {
            UiEvent::MouseMove { position } => {
                let rect = self.base.rect;
                if !rect.contains(*position) {
                    self.hovered_row = None;
                    self.hovered_button = None;
                    return EventResponse::Ignored;
                }

                // Handle scrollbar drag
                if self.dragging_scrollbar {
                    self.handle_scrollbar_drag(position.y);
                    return EventResponse::Handled;
                }

                // Check toolbar buttons
                let button_rects = self.toolbar_button_rects();
                self.hovered_button = None;
                for (i, btn_rect) in button_rects.iter().enumerate() {
                    if btn_rect.contains(*position) {
                        self.hovered_button = Some(i);
                        self.hovered_row = None;
                        return EventResponse::Handled;
                    }
                }

                // Check message area
                let msg_rect = self.message_area_rect();
                if msg_rect.contains(*position) {
                    self.hovered_row = self.row_at_y(position.y);
                } else {
                    self.hovered_row = None;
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
                if !rect.contains(*position) {
                    return EventResponse::Ignored;
                }

                match state {
                    ButtonState::Pressed => {
                        // Check scrollbar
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
                                    self.scroll_offset -= visible_height;
                                } else {
                                    self.scroll_offset += visible_height;
                                }
                                self.clamp_scroll();
                                return EventResponse::Handled;
                            }
                        }

                        // Check toolbar buttons
                        let button_rects = self.toolbar_button_rects();
                        for (i, btn_rect) in button_rects.iter().enumerate() {
                            if btn_rect.contains(*position) {
                                if i == 0 {
                                    // Clear button
                                    self.clear();
                                } else {
                                    // Filter buttons
                                    let filter = match i {
                                        1 => None, // All
                                        2 => Some(LogLevel::Info),
                                        3 => Some(LogLevel::Warn),
                                        4 => Some(LogLevel::Error),
                                        _ => None,
                                    };
                                    self.set_filter(filter);
                                }
                                return EventResponse::Handled;
                            }
                        }

                        // Check message click
                        let msg_rect = self.message_area_rect();
                        if msg_rect.contains(*position) {
                            if let Some(row) = self.row_at_y(position.y) {
                                self.selected_row = Some(row);
                                self.pending_events
                                    .push(ConsolePanelEvent::MessageClicked(row));
                                return EventResponse::Handled;
                            }
                        }

                        EventResponse::Ignored
                    }

                    ButtonState::Released => {
                        if self.dragging_scrollbar {
                            self.dragging_scrollbar = false;
                            return EventResponse::Handled;
                        }
                        EventResponse::Ignored
                    }
                }
            }

            UiEvent::MouseWheel { delta, position } => {
                let rect = self.base.rect;
                if !rect.contains(*position) {
                    return EventResponse::Ignored;
                }

                // Only scroll in message area
                let msg_rect = self.message_area_rect();
                if msg_rect.contains(*position) || self.scrollbar_track_rect().contains(*position) {
                    const SCROLL_SPEED: f32 = 30.0;
                    self.scroll_offset -= delta.y * SCROLL_SPEED;
                    self.clamp_scroll();
                    return EventResponse::Handled;
                }

                EventResponse::Ignored
            }

            UiEvent::FocusLost => {
                self.hovered_row = None;
                self.hovered_button = None;
                self.dragging_scrollbar = false;
                EventResponse::Handled
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let theme = ctx.theme;

        // Note: update_filter() is called in handle_event when filter changes
        // We no longer call it here to avoid undefined behavior

        // Background
        let bg_color = self.background_color.unwrap_or(theme.background_secondary);
        ctx.rect(rect, bg_color);

        // Draw toolbar
        self.draw_toolbar(ctx);

        // Draw messages
        self.draw_messages(ctx);

        // Draw scrollbar
        if self.needs_scrollbar() {
            self.draw_scrollbar(ctx);
        }
    }
}

impl ConsolePanel {
    /// Draws the toolbar with buttons.
    fn draw_toolbar(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let theme = ctx.theme;

        // Toolbar background
        let toolbar_rect = Rect::new(rect.x, rect.y, rect.width, self.toolbar_height);
        ctx.rect(toolbar_rect, theme.background);

        // Toolbar bottom border
        let border_rect = Rect::new(rect.x, rect.y + self.toolbar_height - 1.0, rect.width, 1.0);
        ctx.rect(border_rect, theme.border);

        let button_rects = self.toolbar_button_rects();
        let font_size = theme.font_size_small;

        // Define button colors
        let button_bg = Color::from_hex("#3c3c3c").unwrap_or(theme.background_secondary);
        let button_hover = Color::from_hex("#4a4a4a").unwrap_or(theme.background_hover);
        let button_active = Color::from_hex("#094771").unwrap_or(theme.accent);

        // Clear button
        if let Some(btn_rect) = button_rects.first() {
            let is_hovered = self.hovered_button == Some(0);
            let bg = if is_hovered { button_hover } else { button_bg };
            ctx.rounded_rect(*btn_rect, bg, theme.border_radius_small);

            // Draw border for non-hovered state
            if !is_hovered {
                ctx.rounded_rect_outline(*btn_rect, theme.border, 1.0, theme.border_radius_small);
            }

            let text_x = btn_rect.x + (btn_rect.width - 30.0) * 0.5;
            let text_y = btn_rect.y + (btn_rect.height - font_size) * 0.5;
            ctx.text(
                "Clear",
                Vec2::new(text_x, text_y),
                font_size,
                theme.foreground,
            );
        }

        // Filter buttons
        let filter_buttons = [
            (FilterButton::All, 1),
            (FilterButton::Info, 2),
            (FilterButton::Warn, 3),
            (FilterButton::Error, 4),
        ];

        for (button, idx) in filter_buttons {
            if let Some(btn_rect) = button_rects.get(idx) {
                let is_active = button.to_filter() == self.filter;
                let is_hovered = self.hovered_button == Some(idx);

                let bg = if is_active {
                    button_active
                } else if is_hovered {
                    button_hover
                } else {
                    button_bg
                };

                ctx.rounded_rect(*btn_rect, bg, theme.border_radius_small);

                // Draw border for inactive, non-hovered buttons
                if !is_active && !is_hovered {
                    ctx.rounded_rect_outline(
                        *btn_rect,
                        theme.border,
                        1.0,
                        theme.border_radius_small,
                    );
                }

                let label = button.label();
                let text_width = label.len() as f32 * font_size * 0.6;
                let text_x = btn_rect.x + (btn_rect.width - text_width) * 0.5;
                let text_y = btn_rect.y + (btn_rect.height - font_size) * 0.5;

                let text_color = if is_active {
                    Color::WHITE
                } else if is_hovered {
                    theme.foreground
                } else {
                    theme.foreground_secondary
                };

                ctx.text(label, Vec2::new(text_x, text_y), font_size, text_color);
            }
        }

        // Message count
        let count_text = format!("{} messages", self.filtered_indices.len());
        let count_x = rect.x + rect.width - 100.0;
        let count_y = rect.y + (self.toolbar_height - font_size) * 0.5;
        ctx.text(
            &count_text,
            Vec2::new(count_x, count_y),
            font_size,
            theme.foreground_secondary,
        );
    }

    /// Draws the message list.
    fn draw_messages(&self, ctx: &mut DrawContext) {
        let theme = ctx.theme;
        let msg_rect = self.message_area_rect();

        // Clip to message area
        ctx.push_clip(msg_rect);

        let font_size = theme.font_size_small;
        let selection_color = self.selection_color.unwrap_or(theme.background_active);
        let hover_color = self.hover_color.unwrap_or(theme.background_hover);

        // Calculate visible range
        let first_visible = (self.scroll_offset / self.row_height).floor() as usize;
        let visible_count = ((msg_rect.height / self.row_height).ceil() as usize) + 1;
        let last_visible = (first_visible + visible_count).min(self.filtered_indices.len());

        for i in first_visible..last_visible {
            let msg_idx = self.filtered_indices[i];
            let msg = &self.messages[msg_idx];

            let y = msg_rect.y + (i as f32 * self.row_height) - self.scroll_offset;
            let row_rect = Rect::new(msg_rect.x, y, msg_rect.width, self.row_height);

            // Draw selection/hover background
            if self.selected_row == Some(i) {
                ctx.rect(row_rect, selection_color);
            } else if self.hovered_row == Some(i) {
                ctx.rect(row_rect, hover_color);
            }

            // Draw timestamp
            let timestamp_x = msg_rect.x + 4.0;
            let text_y = y + (self.row_height - font_size) * 0.5;
            ctx.text(
                format!("[{}]", msg.timestamp),
                Vec2::new(timestamp_x, text_y),
                font_size,
                theme.foreground_secondary,
            );

            // Draw level prefix
            let level_x = timestamp_x + 70.0;
            ctx.text(
                msg.level.prefix(),
                Vec2::new(level_x, text_y),
                font_size,
                msg.level.color(),
            );

            // Draw message
            let message_x = level_x + 35.0;
            let message_color = self.text_color.unwrap_or(msg.level.color());
            ctx.text(
                &msg.message,
                Vec2::new(message_x, text_y),
                font_size,
                message_color,
            );
        }

        ctx.pop_clip();
    }

    /// Draws the scrollbar.
    fn draw_scrollbar(&self, ctx: &mut DrawContext) {
        let theme = ctx.theme;
        let track = self.scrollbar_track_rect();
        let thumb = self.scrollbar_thumb_rect();

        // Track
        ctx.rounded_rect(track, theme.background, theme.border_radius_small);

        // Thumb
        let thumb_color = if self.dragging_scrollbar {
            theme.foreground
        } else {
            theme.border
        };

        // Inset thumb slightly
        let thumb_inset = Rect::new(
            thumb.x + 2.0,
            thumb.y + 2.0,
            thumb.width - 4.0,
            thumb.height - 4.0,
        );
        ctx.rounded_rect(thumb_inset, thumb_color, theme.border_radius_small);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // =========================================================================
    // LogLevel tests
    // =========================================================================

    #[test]
    fn test_log_level_display_name() {
        assert_eq!(LogLevel::Debug.display_name(), "DEBUG");
        assert_eq!(LogLevel::Info.display_name(), "INFO");
        assert_eq!(LogLevel::Warn.display_name(), "WARN");
        assert_eq!(LogLevel::Error.display_name(), "ERROR");
    }

    #[test]
    fn test_log_level_prefix() {
        assert_eq!(LogLevel::Debug.prefix(), "DBG");
        assert_eq!(LogLevel::Info.prefix(), "INF");
        assert_eq!(LogLevel::Warn.prefix(), "WRN");
        assert_eq!(LogLevel::Error.prefix(), "ERR");
    }

    #[test]
    fn test_log_level_color() {
        // Each level should have a distinct color
        let debug_color = LogLevel::Debug.color();
        let info_color = LogLevel::Info.color();
        let warn_color = LogLevel::Warn.color();
        let error_color = LogLevel::Error.color();

        // Debug is gray
        assert!(debug_color.r < 0.6);
        assert!(debug_color.g < 0.6);

        // Info is white
        assert!(info_color.r > 0.9);
        assert!(info_color.g > 0.9);
        assert!(info_color.b > 0.9);

        // Warn is yellow
        assert!(warn_color.r > 0.9);
        assert!(warn_color.g > 0.7);
        assert!(warn_color.b < 0.2);

        // Error is red
        assert!(error_color.r > 0.9);
        assert!(error_color.g < 0.5);
        assert!(error_color.b < 0.5);
    }

    #[test]
    fn test_log_level_equality() {
        assert_eq!(LogLevel::Debug, LogLevel::Debug);
        assert_ne!(LogLevel::Debug, LogLevel::Info);
        assert_ne!(LogLevel::Warn, LogLevel::Error);
    }

    // =========================================================================
    // LogMessage tests
    // =========================================================================

    #[test]
    fn test_log_message_new() {
        let msg = LogMessage::new(LogLevel::Info, "Test message");
        assert_eq!(msg.level, LogLevel::Info);
        assert_eq!(msg.message, "Test message");
        assert!(!msg.timestamp.is_empty());
    }

    #[test]
    fn test_log_message_with_timestamp() {
        let msg = LogMessage::with_timestamp(LogLevel::Warn, "Warning!", "12:34:56");
        assert_eq!(msg.level, LogLevel::Warn);
        assert_eq!(msg.message, "Warning!");
        assert_eq!(msg.timestamp, "12:34:56");
    }

    #[test]
    fn test_log_message_clone() {
        let msg = LogMessage::new(LogLevel::Error, "Error occurred");
        let cloned = msg.clone();
        assert_eq!(cloned.level, msg.level);
        assert_eq!(cloned.message, msg.message);
        assert_eq!(cloned.timestamp, msg.timestamp);
    }

    // =========================================================================
    // ConsolePanel tests
    // =========================================================================

    #[test]
    fn test_console_panel_new() {
        let panel = ConsolePanel::new();
        assert!(panel.messages.is_empty());
        assert!(panel.filter.is_none());
        assert!(panel.auto_scroll);
        assert_eq!(panel.max_messages, 10000);
    }

    #[test]
    fn test_console_panel_default() {
        let panel = ConsolePanel::default();
        assert!(panel.messages.is_empty());
    }

    #[test]
    fn test_console_panel_add_message() {
        let mut panel = ConsolePanel::new();
        panel.add_message(LogLevel::Info, "Test");
        assert_eq!(panel.message_count(), 1);
        assert_eq!(panel.messages[0].message, "Test");
        assert_eq!(panel.messages[0].level, LogLevel::Info);
    }

    #[test]
    fn test_console_panel_convenience_methods() {
        let mut panel = ConsolePanel::new();
        panel.debug("Debug message");
        panel.info("Info message");
        panel.warn("Warn message");
        panel.error("Error message");

        assert_eq!(panel.message_count(), 4);
        assert_eq!(panel.messages[0].level, LogLevel::Debug);
        assert_eq!(panel.messages[1].level, LogLevel::Info);
        assert_eq!(panel.messages[2].level, LogLevel::Warn);
        assert_eq!(panel.messages[3].level, LogLevel::Error);
    }

    #[test]
    fn test_console_panel_clear() {
        let mut panel = ConsolePanel::new();
        panel.info("Message 1");
        panel.info("Message 2");
        assert_eq!(panel.message_count(), 2);

        panel.clear();
        assert_eq!(panel.message_count(), 0);
        assert!(panel.has_events());

        let events = panel.take_events();
        assert!(matches!(events[0], ConsolePanelEvent::Clear));
    }

    #[test]
    fn test_console_panel_filter() {
        let mut panel = ConsolePanel::new();
        panel.info("Info 1");
        panel.warn("Warn 1");
        panel.error("Error 1");
        panel.info("Info 2");

        // No filter - show all
        panel.update_filter();
        assert_eq!(panel.filtered_indices.len(), 4);

        // Filter by warn
        panel.set_filter(Some(LogLevel::Warn));
        panel.update_filter();
        assert_eq!(panel.filtered_indices.len(), 1);

        // Filter by info
        panel.set_filter(Some(LogLevel::Info));
        panel.update_filter();
        assert_eq!(panel.filtered_indices.len(), 2);

        // Clear filter
        panel.set_filter(None);
        panel.update_filter();
        assert_eq!(panel.filtered_indices.len(), 4);
    }

    #[test]
    fn test_console_panel_max_messages() {
        let mut panel = ConsolePanel::new().with_max_messages(5);

        for i in 0..10 {
            panel.info(format!("Message {i}"));
        }

        assert_eq!(panel.message_count(), 5);
        // Oldest messages should be removed
        assert_eq!(panel.messages[0].message, "Message 5");
        assert_eq!(panel.messages[4].message, "Message 9");
    }

    #[test]
    fn test_console_panel_take_events() {
        let mut panel = ConsolePanel::new();
        panel.set_filter(Some(LogLevel::Error));

        assert!(panel.has_events());
        let events = panel.take_events();
        assert!(!events.is_empty());
        assert!(!panel.has_events());
    }

    #[test]
    fn test_console_panel_auto_scroll() {
        let mut panel = ConsolePanel::new();
        assert!(panel.is_auto_scroll_enabled());

        panel.set_auto_scroll(false);
        assert!(!panel.is_auto_scroll_enabled());

        panel.set_auto_scroll(true);
        assert!(panel.is_auto_scroll_enabled());
    }

    #[test]
    fn test_console_panel_with_methods() {
        let panel = ConsolePanel::new()
            .with_row_height(25.0)
            .with_max_messages(100)
            .with_auto_scroll(false);

        assert_eq!(panel.row_height, 25.0);
        assert_eq!(panel.max_messages, 100);
        assert!(!panel.auto_scroll);
    }

    #[test]
    fn test_console_panel_filter_events() {
        let mut panel = ConsolePanel::new();
        panel.set_filter(Some(LogLevel::Error));

        let events = panel.take_events();
        assert_eq!(events.len(), 1);
        match &events[0] {
            ConsolePanelEvent::FilterChanged(filter) => {
                assert_eq!(*filter, Some(LogLevel::Error));
            }
            _ => panic!("Expected FilterChanged event"),
        }
    }

    // =========================================================================
    // ConsolePanelEvent tests
    // =========================================================================

    #[test]
    fn test_console_panel_event_clear() {
        let event = ConsolePanelEvent::Clear;
        assert!(matches!(event, ConsolePanelEvent::Clear));
    }

    #[test]
    fn test_console_panel_event_filter_changed() {
        let event = ConsolePanelEvent::FilterChanged(Some(LogLevel::Warn));
        match event {
            ConsolePanelEvent::FilterChanged(filter) => {
                assert_eq!(filter, Some(LogLevel::Warn));
            }
            _ => panic!("Expected FilterChanged event"),
        }
    }

    #[test]
    fn test_console_panel_event_message_clicked() {
        let event = ConsolePanelEvent::MessageClicked(5);
        match event {
            ConsolePanelEvent::MessageClicked(idx) => {
                assert_eq!(idx, 5);
            }
            _ => panic!("Expected MessageClicked event"),
        }
    }

    #[test]
    fn test_console_panel_event_clone() {
        let event = ConsolePanelEvent::FilterChanged(Some(LogLevel::Info));
        let cloned = event.clone();
        match cloned {
            ConsolePanelEvent::FilterChanged(filter) => {
                assert_eq!(filter, Some(LogLevel::Info));
            }
            _ => panic!("Expected FilterChanged event"),
        }
    }
}
