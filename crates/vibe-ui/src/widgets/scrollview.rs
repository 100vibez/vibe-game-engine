//! `ScrollView` widget - a scrollable content container.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, MouseButton, UiEvent};
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, Rect, Size, Widget, WidgetBase};

/// Scrollbar width in pixels.
const SCROLLBAR_WIDTH: f32 = 12.0;

/// Minimum scrollbar thumb size in pixels.
const MIN_THUMB_SIZE: f32 = 20.0;

/// A scrollable content container widget.
///
/// `ScrollView` provides vertical and optional horizontal scrolling
/// for content that exceeds the visible area.
///
/// # Example
///
/// ```ignore
/// let scroll = ScrollView::new()
///     .with_layout(LayoutStyle::new().width_px(300.0).height_px(400.0))
///     .with_horizontal_scroll(true);
/// ```
pub struct ScrollView {
    base: WidgetBase,

    /// Current scroll offset (X).
    pub scroll_x: f32,
    /// Current scroll offset (Y).
    pub scroll_y: f32,

    /// Total content size (set by user or calculated from children).
    pub content_width: f32,
    /// Total content height.
    pub content_height: f32,

    /// Whether horizontal scrolling is enabled.
    pub horizontal_scroll: bool,
    /// Whether vertical scrolling is enabled.
    pub vertical_scroll: bool,

    /// Whether to show scrollbars only when needed.
    pub auto_hide_scrollbars: bool,

    /// Scrollbar track color.
    pub scrollbar_track_color: Option<Color>,
    /// Scrollbar thumb color.
    pub scrollbar_thumb_color: Option<Color>,

    // Interaction state
    /// Whether the vertical scrollbar thumb is being dragged.
    dragging_vertical: bool,
    /// Whether the horizontal scrollbar thumb is being dragged.
    dragging_horizontal: bool,
    /// Mouse position when drag started.
    drag_start_y: f32,
    /// Scroll position when drag started.
    drag_start_scroll_y: f32,
    /// Mouse position when horizontal drag started.
    drag_start_x: f32,
    /// Scroll position when horizontal drag started.
    drag_start_scroll_x: f32,
    /// Whether mouse is hovering over vertical scrollbar.
    hover_vertical: bool,
    /// Whether mouse is hovering over horizontal scrollbar.
    hover_horizontal: bool,
}

impl ScrollView {
    /// Creates a new scroll view with default settings.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("ScrollView"),
            scroll_x: 0.0,
            scroll_y: 0.0,
            content_width: 0.0,
            content_height: 0.0,
            horizontal_scroll: false,
            vertical_scroll: true,
            auto_hide_scrollbars: true,
            scrollbar_track_color: None,
            scrollbar_thumb_color: None,
            dragging_vertical: false,
            dragging_horizontal: false,
            drag_start_y: 0.0,
            drag_start_scroll_y: 0.0,
            drag_start_x: 0.0,
            drag_start_scroll_x: 0.0,
            hover_vertical: false,
            hover_horizontal: false,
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

    /// Enables or disables horizontal scrolling.
    #[must_use]
    pub fn with_horizontal_scroll(mut self, enabled: bool) -> Self {
        self.horizontal_scroll = enabled;
        self
    }

    /// Enables or disables vertical scrolling.
    #[must_use]
    pub fn with_vertical_scroll(mut self, enabled: bool) -> Self {
        self.vertical_scroll = enabled;
        self
    }

    /// Sets the content size manually.
    ///
    /// Use this when you know the content size ahead of time,
    /// or when content size cannot be determined from children.
    #[must_use]
    pub fn with_content_size(mut self, width: f32, height: f32) -> Self {
        self.content_width = width;
        self.content_height = height;
        self
    }

    /// Sets whether scrollbars auto-hide when not needed.
    #[must_use]
    pub fn with_auto_hide_scrollbars(mut self, auto_hide: bool) -> Self {
        self.auto_hide_scrollbars = auto_hide;
        self
    }

    /// Sets a custom scrollbar track color.
    #[must_use]
    pub fn with_track_color(mut self, color: Color) -> Self {
        self.scrollbar_track_color = Some(color);
        self
    }

    /// Sets a custom scrollbar thumb color.
    #[must_use]
    pub fn with_thumb_color(mut self, color: Color) -> Self {
        self.scrollbar_thumb_color = Some(color);
        self
    }

    /// Returns the current scroll offset.
    #[must_use]
    pub fn scroll_offset(&self) -> Vec2 {
        Vec2::new(self.scroll_x, self.scroll_y)
    }

    /// Sets the scroll offset.
    pub fn set_scroll_offset(&mut self, x: f32, y: f32) {
        self.scroll_x = x;
        self.scroll_y = y;
        self.clamp_scroll();
    }

    /// Scrolls to make a position visible.
    pub fn scroll_to(&mut self, x: f32, y: f32) {
        let visible_width = self.visible_width();
        let visible_height = self.visible_height();

        // Scroll horizontally if needed
        if x < self.scroll_x {
            self.scroll_x = x;
        } else if x > self.scroll_x + visible_width {
            self.scroll_x = x - visible_width;
        }

        // Scroll vertically if needed
        if y < self.scroll_y {
            self.scroll_y = y;
        } else if y > self.scroll_y + visible_height {
            self.scroll_y = y - visible_height;
        }

        self.clamp_scroll();
    }

    /// Scrolls to the top.
    pub fn scroll_to_top(&mut self) {
        self.scroll_y = 0.0;
    }

    /// Scrolls to the bottom.
    pub fn scroll_to_bottom(&mut self) {
        self.scroll_y = self.max_scroll_y();
    }

    /// Sets the content size.
    pub fn set_content_size(&mut self, width: f32, height: f32) {
        self.content_width = width;
        self.content_height = height;
        self.clamp_scroll();
    }

    /// Returns the visible width (viewport width).
    fn visible_width(&self) -> f32 {
        let rect = self.base.rect;
        let scrollbar_offset = if self.needs_vertical_scrollbar() {
            SCROLLBAR_WIDTH
        } else {
            0.0
        };
        (rect.width - scrollbar_offset).max(0.0)
    }

    /// Returns the visible height (viewport height).
    fn visible_height(&self) -> f32 {
        let rect = self.base.rect;
        let scrollbar_offset = if self.needs_horizontal_scrollbar() {
            SCROLLBAR_WIDTH
        } else {
            0.0
        };
        (rect.height - scrollbar_offset).max(0.0)
    }

    /// Returns the maximum horizontal scroll offset.
    fn max_scroll_x(&self) -> f32 {
        (self.content_width - self.visible_width()).max(0.0)
    }

    /// Returns the maximum vertical scroll offset.
    fn max_scroll_y(&self) -> f32 {
        (self.content_height - self.visible_height()).max(0.0)
    }

    /// Returns whether a vertical scrollbar is needed.
    fn needs_vertical_scrollbar(&self) -> bool {
        if !self.vertical_scroll {
            return false;
        }
        if self.auto_hide_scrollbars {
            self.content_height > self.base.rect.height
        } else {
            true
        }
    }

    /// Returns whether a horizontal scrollbar is needed.
    fn needs_horizontal_scrollbar(&self) -> bool {
        if !self.horizontal_scroll {
            return false;
        }
        if self.auto_hide_scrollbars {
            self.content_width > self.base.rect.width
        } else {
            true
        }
    }

    /// Clamps scroll offset to valid range.
    fn clamp_scroll(&mut self) {
        self.scroll_x = self.scroll_x.clamp(0.0, self.max_scroll_x());
        self.scroll_y = self.scroll_y.clamp(0.0, self.max_scroll_y());
    }

    /// Returns the rectangle for the vertical scrollbar track.
    fn vertical_track_rect(&self) -> Rect {
        let rect = self.base.rect;
        let bottom_offset = if self.needs_horizontal_scrollbar() {
            SCROLLBAR_WIDTH
        } else {
            0.0
        };
        Rect::new(
            rect.x + rect.width - SCROLLBAR_WIDTH,
            rect.y,
            SCROLLBAR_WIDTH,
            rect.height - bottom_offset,
        )
    }

    /// Returns the rectangle for the horizontal scrollbar track.
    fn horizontal_track_rect(&self) -> Rect {
        let rect = self.base.rect;
        let right_offset = if self.needs_vertical_scrollbar() {
            SCROLLBAR_WIDTH
        } else {
            0.0
        };
        Rect::new(
            rect.x,
            rect.y + rect.height - SCROLLBAR_WIDTH,
            rect.width - right_offset,
            SCROLLBAR_WIDTH,
        )
    }

    /// Returns the rectangle for the vertical scrollbar thumb.
    fn vertical_thumb_rect(&self) -> Rect {
        let track = self.vertical_track_rect();
        let visible_height = self.visible_height();
        let content_height = self.content_height.max(1.0);

        // Calculate thumb size proportional to visible/content ratio
        let thumb_ratio = (visible_height / content_height).min(1.0);
        let thumb_height = (thumb_ratio * track.height).max(MIN_THUMB_SIZE);

        // Calculate thumb position
        let max_scroll = self.max_scroll_y();
        let scroll_ratio = if max_scroll > 0.0 {
            self.scroll_y / max_scroll
        } else {
            0.0
        };
        let thumb_travel = track.height - thumb_height;
        let thumb_y = track.y + scroll_ratio * thumb_travel;

        Rect::new(track.x, thumb_y, track.width, thumb_height)
    }

    /// Returns the rectangle for the horizontal scrollbar thumb.
    fn horizontal_thumb_rect(&self) -> Rect {
        let track = self.horizontal_track_rect();
        let visible_width = self.visible_width();
        let content_width = self.content_width.max(1.0);

        // Calculate thumb size proportional to visible/content ratio
        let thumb_ratio = (visible_width / content_width).min(1.0);
        let thumb_width = (thumb_ratio * track.width).max(MIN_THUMB_SIZE);

        // Calculate thumb position
        let max_scroll = self.max_scroll_x();
        let scroll_ratio = if max_scroll > 0.0 {
            self.scroll_x / max_scroll
        } else {
            0.0
        };
        let thumb_travel = track.width - thumb_width;
        let thumb_x = track.x + scroll_ratio * thumb_travel;

        Rect::new(thumb_x, track.y, thumb_width, track.height)
    }

    /// Returns the content viewport rectangle (visible area for content).
    #[must_use]
    pub fn viewport_rect(&self) -> Rect {
        let rect = self.base.rect;
        Rect::new(rect.x, rect.y, self.visible_width(), self.visible_height())
    }

    /// Handles mouse wheel scrolling.
    fn handle_scroll(&mut self, delta: Vec2) {
        const SCROLL_SPEED: f32 = 30.0;

        if self.vertical_scroll && delta.y != 0.0 {
            self.scroll_y -= delta.y * SCROLL_SPEED;
        }

        if self.horizontal_scroll && delta.x != 0.0 {
            self.scroll_x -= delta.x * SCROLL_SPEED;
        }

        self.clamp_scroll();
    }

    /// Handles vertical scrollbar thumb drag.
    fn handle_vertical_drag(&mut self, mouse_y: f32) {
        let track = self.vertical_track_rect();
        let thumb_height = self.vertical_thumb_rect().height;
        let thumb_travel = track.height - thumb_height;

        if thumb_travel > 0.0 {
            let delta_y = mouse_y - self.drag_start_y;
            let scroll_per_pixel = self.max_scroll_y() / thumb_travel;
            self.scroll_y = self.drag_start_scroll_y + delta_y * scroll_per_pixel;
            self.clamp_scroll();
        }
    }

    /// Handles horizontal scrollbar thumb drag.
    fn handle_horizontal_drag(&mut self, mouse_x: f32) {
        let track = self.horizontal_track_rect();
        let thumb_width = self.horizontal_thumb_rect().width;
        let thumb_travel = track.width - thumb_width;

        if thumb_travel > 0.0 {
            let delta_x = mouse_x - self.drag_start_x;
            let scroll_per_pixel = self.max_scroll_x() / thumb_travel;
            self.scroll_x = self.drag_start_scroll_x + delta_x * scroll_per_pixel;
            self.clamp_scroll();
        }
    }
}

impl Default for ScrollView {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for ScrollView {
    impl_widget_base!(ScrollView);

    fn measure(&self, _ctx: &crate::widget::MeasureContext) -> Size {
        // ScrollView takes as much space as given, or content size if smaller
        Size::new(
            self.content_width + SCROLLBAR_WIDTH,
            self.content_height + SCROLLBAR_WIDTH,
        )
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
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
                // Handle drag
                if self.dragging_vertical {
                    self.handle_vertical_drag(position.y);
                    return EventResponse::Handled;
                }
                if self.dragging_horizontal {
                    self.handle_horizontal_drag(position.x);
                    return EventResponse::Handled;
                }

                // Update hover state
                if self.needs_vertical_scrollbar() {
                    let thumb = self.vertical_thumb_rect();
                    self.hover_vertical = thumb.contains(*position);
                }
                if self.needs_horizontal_scrollbar() {
                    let thumb = self.horizontal_thumb_rect();
                    self.hover_horizontal = thumb.contains(*position);
                }

                EventResponse::Ignored
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state,
                position,
                modifiers: _,
            } => {
                match state {
                    ButtonState::Pressed => {
                        // Check if clicked on vertical scrollbar thumb
                        if self.needs_vertical_scrollbar() {
                            let thumb = self.vertical_thumb_rect();
                            if thumb.contains(*position) {
                                self.dragging_vertical = true;
                                self.drag_start_y = position.y;
                                self.drag_start_scroll_y = self.scroll_y;
                                return EventResponse::Handled;
                            }

                            // Check if clicked on vertical track (page scroll)
                            let track = self.vertical_track_rect();
                            if track.contains(*position) {
                                let visible_height = self.visible_height();
                                if position.y < thumb.y {
                                    // Page up
                                    self.scroll_y -= visible_height;
                                } else {
                                    // Page down
                                    self.scroll_y += visible_height;
                                }
                                self.clamp_scroll();
                                return EventResponse::Handled;
                            }
                        }

                        // Check if clicked on horizontal scrollbar thumb
                        if self.needs_horizontal_scrollbar() {
                            let thumb = self.horizontal_thumb_rect();
                            if thumb.contains(*position) {
                                self.dragging_horizontal = true;
                                self.drag_start_x = position.x;
                                self.drag_start_scroll_x = self.scroll_x;
                                return EventResponse::Handled;
                            }

                            // Check if clicked on horizontal track (page scroll)
                            let track = self.horizontal_track_rect();
                            if track.contains(*position) {
                                let visible_width = self.visible_width();
                                if position.x < thumb.x {
                                    // Page left
                                    self.scroll_x -= visible_width;
                                } else {
                                    // Page right
                                    self.scroll_x += visible_width;
                                }
                                self.clamp_scroll();
                                return EventResponse::Handled;
                            }
                        }

                        EventResponse::Ignored
                    }

                    ButtonState::Released => {
                        if self.dragging_vertical || self.dragging_horizontal {
                            self.dragging_vertical = false;
                            self.dragging_horizontal = false;
                            EventResponse::Handled
                        } else {
                            EventResponse::Ignored
                        }
                    }
                }
            }

            UiEvent::FocusLost => {
                self.dragging_vertical = false;
                self.dragging_horizontal = false;
                self.hover_vertical = false;
                self.hover_horizontal = false;
                EventResponse::Ignored
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let theme = ctx.theme;

        // Get colors from theme or use custom
        let track_color = self
            .scrollbar_track_color
            .unwrap_or(theme.background_secondary);
        let thumb_color = self.scrollbar_thumb_color.unwrap_or(theme.border);
        let thumb_hover_color = theme.foreground_secondary;
        let thumb_drag_color = theme.foreground;

        // Calculate viewport for clipping
        let viewport = self.viewport_rect();

        // Push clip for content area
        ctx.push_clip(viewport);

        // Note: Children drawing would happen here in the UI system.
        // The content offset would be applied when drawing children:
        // child_position = child_layout_position - scroll_offset

        // Pop clip after content
        ctx.pop_clip();

        // Draw vertical scrollbar
        if self.needs_vertical_scrollbar() {
            let track = self.vertical_track_rect();
            let thumb = self.vertical_thumb_rect();

            // Draw track
            ctx.rounded_rect(track, track_color, theme.border_radius_small);

            // Draw thumb with state-based color
            let color = if self.dragging_vertical {
                thumb_drag_color
            } else if self.hover_vertical {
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

        // Draw horizontal scrollbar
        if self.needs_horizontal_scrollbar() {
            let track = self.horizontal_track_rect();
            let thumb = self.horizontal_thumb_rect();

            // Draw track
            ctx.rounded_rect(track, track_color, theme.border_radius_small);

            // Draw thumb with state-based color
            let color = if self.dragging_horizontal {
                thumb_drag_color
            } else if self.hover_horizontal {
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

        // Draw corner square if both scrollbars are visible
        if self.needs_vertical_scrollbar() && self.needs_horizontal_scrollbar() {
            let corner = Rect::new(
                rect.x + rect.width - SCROLLBAR_WIDTH,
                rect.y + rect.height - SCROLLBAR_WIDTH,
                SCROLLBAR_WIDTH,
                SCROLLBAR_WIDTH,
            );
            ctx.rect(corner, track_color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_view_default_vertical_only() {
        let sv = ScrollView::new();
        assert!(sv.vertical_scroll);
        assert!(!sv.horizontal_scroll);
    }

    #[test]
    fn scroll_view_clamps_to_valid_range() {
        let mut sv = ScrollView::new();
        sv.base.rect = Rect::new(0.0, 0.0, 100.0, 100.0);
        sv.content_height = 500.0;

        // Test clamping to max
        sv.set_scroll_offset(0.0, 1000.0);
        assert_eq!(sv.scroll_y, 400.0); // 500 - 100 = 400

        // Test clamping to min
        sv.set_scroll_offset(0.0, -100.0);
        assert_eq!(sv.scroll_y, 0.0);
    }

    #[test]
    fn scroll_view_max_scroll_calculation() {
        let mut sv = ScrollView::new();
        sv.base.rect = Rect::new(0.0, 0.0, 200.0, 300.0);
        sv.content_width = 400.0;
        sv.content_height = 600.0;
        sv.horizontal_scroll = true;

        // Vertical: 600 - (300 - scrollbar) = ~312 (with scrollbar offset)
        assert!(sv.max_scroll_y() > 0.0);

        // Horizontal: 400 - (200 - scrollbar) = ~212 (with scrollbar offset)
        assert!(sv.max_scroll_x() > 0.0);
    }

    #[test]
    fn scroll_view_thumb_size_proportional() {
        let mut sv = ScrollView::new();
        sv.base.rect = Rect::new(0.0, 0.0, 100.0, 100.0);
        sv.content_height = 200.0; // 2x visible height

        let thumb = sv.vertical_thumb_rect();
        let track = sv.vertical_track_rect();

        // Thumb should be roughly half the track height (proportional to visible/content)
        assert!(thumb.height < track.height);
        assert!(thumb.height >= MIN_THUMB_SIZE);
    }
}
