//! `SplitPanel` widget - a resizable split container.
//!
//! `SplitPanel` divides its area into two panes separated by a draggable splitter.
//! The split can be horizontal (left/right) or vertical (top/bottom).
//!
//! # Example
//!
//! ```ignore
//! let split = SplitPanel::horizontal()
//!     .with_ratio(0.3)  // Left pane gets 30%
//!     .with_first(left_panel_handle)
//!     .with_second(right_panel_handle);
//! ```

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, CursorIcon, EventResponse, MouseButton, UiEvent};
use crate::handle::WidgetHandle;
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

/// Width of the splitter bar in pixels.
const SPLITTER_SIZE: f32 = 4.0;

/// Minimum size for a pane in pixels.
const MIN_PANE_SIZE: f32 = 50.0;

/// Hit detection margin for the splitter (extends clickable area).
const SPLITTER_HIT_MARGIN: f32 = 2.0;

/// Default minimum ratio (10%).
const MIN_RATIO: f32 = 0.1;

/// Default maximum ratio (90%).
const MAX_RATIO: f32 = 0.9;

/// Direction of the split.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDirection {
    /// Split horizontally (left | right panes).
    Horizontal,
    /// Split vertically (top | bottom panes).
    Vertical,
}

impl SplitDirection {
    /// Returns true if this is a horizontal split.
    #[must_use]
    pub fn is_horizontal(&self) -> bool {
        matches!(self, SplitDirection::Horizontal)
    }

    /// Returns true if this is a vertical split.
    #[must_use]
    pub fn is_vertical(&self) -> bool {
        matches!(self, SplitDirection::Vertical)
    }
}

/// A resizable split container widget.
///
/// `SplitPanel` divides its area into two panes with a draggable splitter between them.
/// The splitter position is controlled by a ratio (0.0 to 1.0) representing how much
/// space the first pane gets.
///
/// # Layout
///
/// For horizontal splits:
/// ```text
/// ┌─────────┬─┬─────────────┐
/// │  First  │S│   Second    │
/// │  (30%)  │p│   (70%)     │
/// │         │l│             │
/// └─────────┴─┴─────────────┘
/// ```
///
/// For vertical splits:
/// ```text
/// ┌─────────────────────────┐
/// │         First           │
/// │         (30%)           │
/// ├─────────────────────────┤ <- Splitter
/// │         Second          │
/// │         (70%)           │
/// └─────────────────────────┘
/// ```
pub struct SplitPanel {
    base: WidgetBase,

    /// Direction of the split.
    direction: SplitDirection,

    /// Ratio of space for the first pane (0.0 to 1.0).
    ratio: f32,

    /// Minimum allowed ratio.
    min_ratio: f32,

    /// Maximum allowed ratio.
    max_ratio: f32,

    /// Handle to the first (left/top) child widget.
    first: Option<WidgetHandle>,

    /// Handle to the second (right/bottom) child widget.
    second: Option<WidgetHandle>,

    /// Computed rectangle for the first pane.
    first_rect: Rect,

    /// Computed rectangle for the splitter.
    splitter_rect: Rect,

    /// Computed rectangle for the second pane.
    second_rect: Rect,

    // Interaction state
    /// Whether the splitter is being dragged.
    dragging: bool,

    /// Mouse position when drag started.
    drag_start_pos: f32,

    /// Ratio when drag started.
    drag_start_ratio: f32,

    /// Whether the mouse is hovering over the splitter.
    hover_splitter: bool,

    // Styling
    /// Splitter bar color (None = use theme default).
    pub splitter_color: Option<Color>,

    /// Splitter hover/drag color (None = use theme default).
    pub splitter_hover_color: Option<Color>,

    /// Background color (None = transparent).
    pub background: Option<Color>,
}

impl SplitPanel {
    /// Creates a new horizontal split panel (left | right).
    #[must_use]
    pub fn horizontal() -> Self {
        Self::new(SplitDirection::Horizontal)
    }

    /// Creates a new vertical split panel (top | bottom).
    #[must_use]
    pub fn vertical() -> Self {
        Self::new(SplitDirection::Vertical)
    }

    /// Creates a new split panel with the specified direction.
    #[must_use]
    pub fn new(direction: SplitDirection) -> Self {
        Self {
            base: WidgetBase::new("SplitPanel"),
            direction,
            ratio: 0.5,
            min_ratio: MIN_RATIO,
            max_ratio: MAX_RATIO,
            first: None,
            second: None,
            first_rect: Rect::ZERO,
            splitter_rect: Rect::ZERO,
            second_rect: Rect::ZERO,
            dragging: false,
            drag_start_pos: 0.0,
            drag_start_ratio: 0.0,
            hover_splitter: false,
            splitter_color: None,
            splitter_hover_color: None,
            background: None,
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

    /// Sets the split ratio (0.0 to 1.0).
    ///
    /// The ratio determines how much space the first pane gets.
    /// A ratio of 0.3 means the first pane gets 30% of the space.
    #[must_use]
    pub fn with_ratio(mut self, ratio: f32) -> Self {
        self.ratio = ratio.clamp(self.min_ratio, self.max_ratio);
        self
    }

    /// Sets the minimum and maximum ratio constraints.
    #[must_use]
    pub fn with_ratio_constraints(mut self, min: f32, max: f32) -> Self {
        self.min_ratio = min.clamp(0.05, 0.5);
        self.max_ratio = max.clamp(0.5, 0.95);
        self.ratio = self.ratio.clamp(self.min_ratio, self.max_ratio);
        self
    }

    /// Sets the first (left/top) child widget.
    #[must_use]
    pub fn with_first(mut self, handle: WidgetHandle) -> Self {
        self.first = Some(handle);
        // Add to base.children for proper layout traversal
        if !self.base.children.contains(&handle) {
            self.base.children.push(handle);
        }
        self
    }

    /// Sets the second (right/bottom) child widget.
    #[must_use]
    pub fn with_second(mut self, handle: WidgetHandle) -> Self {
        self.second = Some(handle);
        // Add to base.children for proper layout traversal
        if !self.base.children.contains(&handle) {
            self.base.children.push(handle);
        }
        self
    }

    /// Sets the splitter color.
    #[must_use]
    pub fn with_splitter_color(mut self, color: Color) -> Self {
        self.splitter_color = Some(color);
        self
    }

    /// Sets the splitter hover color.
    #[must_use]
    pub fn with_splitter_hover_color(mut self, color: Color) -> Self {
        self.splitter_hover_color = Some(color);
        self
    }

    /// Sets the background color.
    #[must_use]
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Returns the split direction.
    #[must_use]
    pub fn direction(&self) -> SplitDirection {
        self.direction
    }

    /// Returns the current ratio.
    #[must_use]
    pub fn ratio(&self) -> f32 {
        self.ratio
    }

    /// Sets the ratio at runtime.
    pub fn set_ratio(&mut self, ratio: f32) {
        self.ratio = ratio.clamp(self.min_ratio, self.max_ratio);
        self.compute_layout();
    }

    /// Returns the first child handle.
    #[must_use]
    pub fn first(&self) -> Option<WidgetHandle> {
        self.first
    }

    /// Returns the second child handle.
    #[must_use]
    pub fn second(&self) -> Option<WidgetHandle> {
        self.second
    }

    /// Sets the first child at runtime.
    pub fn set_first(&mut self, handle: Option<WidgetHandle>) {
        // Remove old first from children if present
        if let Some(old) = self.first {
            self.base.children.retain(|&h| h != old);
        }
        self.first = handle;
        // Add new first to children
        if let Some(new) = handle {
            if !self.base.children.contains(&new) {
                self.base.children.insert(0, new); // First goes at index 0
            }
        }
    }

    /// Sets the second child at runtime.
    pub fn set_second(&mut self, handle: Option<WidgetHandle>) {
        // Remove old second from children if present
        if let Some(old) = self.second {
            self.base.children.retain(|&h| h != old);
        }
        self.second = handle;
        // Add new second to children
        if let Some(new) = handle {
            if !self.base.children.contains(&new) {
                self.base.children.push(new); // Second goes at end
            }
        }
    }

    /// Returns the computed rectangle for the first pane.
    #[must_use]
    pub fn first_rect(&self) -> Rect {
        self.first_rect
    }

    /// Returns the computed rectangle for the second pane.
    #[must_use]
    pub fn second_rect(&self) -> Rect {
        self.second_rect
    }

    /// Returns the computed rectangle for the splitter.
    #[must_use]
    pub fn splitter_rect(&self) -> Rect {
        self.splitter_rect
    }

    /// Returns whether the splitter is currently being dragged.
    #[must_use]
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// Computes the layout of the two panes and splitter.
    fn compute_layout(&mut self) {
        let rect = self.base.rect;

        match self.direction {
            SplitDirection::Horizontal => {
                // Horizontal: left | splitter | right
                let available_width = rect.width - SPLITTER_SIZE;
                let first_width = (available_width * self.ratio).max(MIN_PANE_SIZE);
                let second_width = (available_width - first_width).max(MIN_PANE_SIZE);

                self.first_rect = Rect::new(rect.x, rect.y, first_width, rect.height);

                self.splitter_rect =
                    Rect::new(rect.x + first_width, rect.y, SPLITTER_SIZE, rect.height);

                self.second_rect = Rect::new(
                    rect.x + first_width + SPLITTER_SIZE,
                    rect.y,
                    second_width,
                    rect.height,
                );
            }
            SplitDirection::Vertical => {
                // Vertical: top | splitter | bottom
                let available_height = rect.height - SPLITTER_SIZE;
                let first_height = (available_height * self.ratio).max(MIN_PANE_SIZE);
                let second_height = (available_height - first_height).max(MIN_PANE_SIZE);

                self.first_rect = Rect::new(rect.x, rect.y, rect.width, first_height);

                self.splitter_rect =
                    Rect::new(rect.x, rect.y + first_height, rect.width, SPLITTER_SIZE);

                self.second_rect = Rect::new(
                    rect.x,
                    rect.y + first_height + SPLITTER_SIZE,
                    rect.width,
                    second_height,
                );
            }
        }
    }

    /// Returns the splitter hit-test rectangle (with margin for easier clicking).
    fn splitter_hit_rect(&self) -> Rect {
        let r = self.splitter_rect;
        match self.direction {
            SplitDirection::Horizontal => Rect::new(
                r.x - SPLITTER_HIT_MARGIN,
                r.y,
                r.width + SPLITTER_HIT_MARGIN * 2.0,
                r.height,
            ),
            SplitDirection::Vertical => Rect::new(
                r.x,
                r.y - SPLITTER_HIT_MARGIN,
                r.width,
                r.height + SPLITTER_HIT_MARGIN * 2.0,
            ),
        }
    }

    /// Handles splitter drag based on mouse position.
    fn handle_drag(&mut self, mouse_pos: Vec2) {
        let rect = self.base.rect;

        let (mouse_coord, start_coord, total_size) = match self.direction {
            SplitDirection::Horizontal => (mouse_pos.x, self.drag_start_pos, rect.width),
            SplitDirection::Vertical => (mouse_pos.y, self.drag_start_pos, rect.height),
        };

        // Calculate new ratio based on drag delta
        let available_size = total_size - SPLITTER_SIZE;
        if available_size <= 0.0 {
            return;
        }

        let delta = mouse_coord - start_coord;
        let ratio_delta = delta / available_size;
        let new_ratio = self.drag_start_ratio + ratio_delta;

        self.ratio = new_ratio.clamp(self.min_ratio, self.max_ratio);
        self.compute_layout();
    }
}

impl Default for SplitPanel {
    fn default() -> Self {
        Self::horizontal()
    }
}

impl Widget for SplitPanel {
    impl_widget_base!(SplitPanel);

    fn measure(&self, _ctx: &MeasureContext) -> Size {
        // SplitPanel typically fills available space
        Size::zero()
    }

    fn arrange(&mut self, _ctx: &crate::widget::ArrangeContext, bounds: Rect) {
        self.base.rect = bounds;
        self.compute_layout();
    }

    fn child_bounds(&self, child: WidgetHandle) -> Option<Rect> {
        // Return the computed rect for first or second child
        if Some(child) == self.first {
            Some(self.first_rect)
        } else if Some(child) == self.second {
            Some(self.second_rect)
        } else {
            None
        }
    }

    fn cursor_icon(&self) -> CursorIcon {
        // Show resize cursor when hovering or dragging the splitter
        if self.hover_splitter || self.dragging {
            match self.direction {
                SplitDirection::Horizontal => CursorIcon::ResizeHorizontal,
                SplitDirection::Vertical => CursorIcon::ResizeVertical,
            }
        } else {
            CursorIcon::Default
        }
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseMove { position } => {
                if self.dragging {
                    self.handle_drag(*position);
                    return EventResponse::Handled;
                }

                // Update hover state
                let hit_rect = self.splitter_hit_rect();
                self.hover_splitter = hit_rect.contains(*position);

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
                        let hit_rect = self.splitter_hit_rect();
                        if hit_rect.contains(*position) {
                            self.dragging = true;
                            self.drag_start_pos = match self.direction {
                                SplitDirection::Horizontal => position.x,
                                SplitDirection::Vertical => position.y,
                            };
                            self.drag_start_ratio = self.ratio;
                            return EventResponse::Handled;
                        }
                    }
                    ButtonState::Released => {
                        if self.dragging {
                            self.dragging = false;
                            return EventResponse::Handled;
                        }
                    }
                }
                EventResponse::Ignored
            }

            UiEvent::FocusLost => {
                self.dragging = false;
                self.hover_splitter = false;
                EventResponse::Ignored
            }

            UiEvent::HoverLeave => {
                // Reset hover state when mouse leaves this widget
                self.hover_splitter = false;
                EventResponse::Ignored
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let theme = ctx.theme;

        // Draw background if set
        if let Some(bg) = self.background {
            ctx.rect(self.base.rect, bg);
        }

        // Draw splitter
        let splitter_color = if self.dragging || self.hover_splitter {
            self.splitter_hover_color
                .unwrap_or(theme.foreground_secondary)
        } else {
            self.splitter_color.unwrap_or(theme.border)
        };

        ctx.rect(self.splitter_rect, splitter_color);

        // Draw grip lines on splitter for visual feedback
        self.draw_grip(ctx, splitter_color);
    }
}

impl SplitPanel {
    /// Draws grip lines on the splitter for visual feedback.
    fn draw_grip(&self, ctx: &mut DrawContext, base_color: Color) {
        let r = self.splitter_rect;
        let grip_color = Color::new(
            base_color.r + 0.1,
            base_color.g + 0.1,
            base_color.b + 0.1,
            base_color.a,
        );

        match self.direction {
            SplitDirection::Horizontal => {
                // Vertical grip dots
                let center_y = r.y + r.height / 2.0;
                let line_height = 20.0f32.min(r.height * 0.5);
                let line_y = center_y - line_height / 2.0;
                let dot_x = r.x + r.width / 2.0 - 0.5;

                // Three small dots
                for i in 0..3 {
                    let dot_y = line_y + (i as f32) * 6.0;
                    if dot_y + 2.0 <= r.y + r.height {
                        ctx.rect(Rect::new(dot_x, dot_y, 1.0, 2.0), grip_color);
                    }
                }
            }
            SplitDirection::Vertical => {
                // Horizontal grip lines
                let center_x = r.x + r.width / 2.0;
                let line_width = 20.0f32.min(r.width * 0.5);
                let line_x = center_x - line_width / 2.0;

                // Three small dots
                for i in 0..3 {
                    let dot_x = line_x + (i as f32) * 6.0;
                    if dot_x + 2.0 <= r.x + r.width {
                        ctx.rect(
                            Rect::new(dot_x, r.y + r.height / 2.0 - 0.5, 2.0, 1.0),
                            grip_color,
                        );
                    }
                }
            }
        }
    }
}

/// Event emitted when the split ratio changes.
#[derive(Debug, Clone)]
pub struct SplitRatioChangedEvent {
    /// The new ratio.
    pub ratio: f32,
    /// The old ratio.
    pub old_ratio: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    // =========================================================================
    // SplitDirection tests
    // =========================================================================

    #[test]
    fn split_direction_is_horizontal() {
        assert!(SplitDirection::Horizontal.is_horizontal());
        assert!(!SplitDirection::Vertical.is_horizontal());
    }

    #[test]
    fn split_direction_is_vertical() {
        assert!(SplitDirection::Vertical.is_vertical());
        assert!(!SplitDirection::Horizontal.is_vertical());
    }

    #[test]
    fn split_direction_equality() {
        assert_eq!(SplitDirection::Horizontal, SplitDirection::Horizontal);
        assert_ne!(SplitDirection::Horizontal, SplitDirection::Vertical);
    }

    // =========================================================================
    // SplitPanel construction tests
    // =========================================================================

    #[test]
    fn split_panel_horizontal() {
        let panel = SplitPanel::horizontal();
        assert_eq!(panel.direction(), SplitDirection::Horizontal);
        assert_eq!(panel.ratio(), 0.5);
    }

    #[test]
    fn split_panel_vertical() {
        let panel = SplitPanel::vertical();
        assert_eq!(panel.direction(), SplitDirection::Vertical);
        assert_eq!(panel.ratio(), 0.5);
    }

    #[test]
    fn split_panel_with_ratio() {
        let panel = SplitPanel::horizontal().with_ratio(0.3);
        assert_eq!(panel.ratio(), 0.3);
    }

    #[test]
    fn split_panel_ratio_clamped_min() {
        let panel = SplitPanel::horizontal().with_ratio(0.01);
        assert!(panel.ratio() >= MIN_RATIO);
    }

    #[test]
    fn split_panel_ratio_clamped_max() {
        let panel = SplitPanel::horizontal().with_ratio(0.99);
        assert!(panel.ratio() <= MAX_RATIO);
    }

    #[test]
    fn split_panel_with_ratio_constraints() {
        let panel = SplitPanel::horizontal()
            .with_ratio_constraints(0.2, 0.8)
            .with_ratio(0.1);
        assert!(panel.ratio() >= 0.2);

        let panel = SplitPanel::horizontal()
            .with_ratio_constraints(0.2, 0.8)
            .with_ratio(0.9);
        assert!(panel.ratio() <= 0.8);
    }

    #[test]
    fn split_panel_with_children() {
        let h1 = WidgetHandle::new();
        let h2 = WidgetHandle::new();

        let panel = SplitPanel::horizontal().with_first(h1).with_second(h2);

        assert_eq!(panel.first(), Some(h1));
        assert_eq!(panel.second(), Some(h2));
    }

    #[test]
    fn split_panel_set_ratio() {
        let mut panel = SplitPanel::horizontal();
        panel.base.rect = Rect::new(0.0, 0.0, 400.0, 300.0);

        panel.set_ratio(0.25);
        assert_eq!(panel.ratio(), 0.25);
    }

    #[test]
    fn split_panel_set_ratio_clamped() {
        let mut panel = SplitPanel::horizontal();
        panel.base.rect = Rect::new(0.0, 0.0, 400.0, 300.0);

        panel.set_ratio(0.05);
        assert!(panel.ratio() >= MIN_RATIO);

        panel.set_ratio(0.95);
        assert!(panel.ratio() <= MAX_RATIO);
    }

    // =========================================================================
    // Layout computation tests
    // =========================================================================

    #[test]
    fn split_panel_horizontal_layout() {
        let mut panel = SplitPanel::horizontal().with_ratio(0.5);
        panel.base.rect = Rect::new(0.0, 0.0, 400.0, 300.0);
        panel.compute_layout();

        // Available width = 400 - 4 (splitter) = 396
        // First pane = 396 * 0.5 = 198
        assert!(panel.first_rect.width > 0.0);
        assert!(panel.second_rect.width > 0.0);
        assert_eq!(panel.splitter_rect.width, SPLITTER_SIZE);
        assert_eq!(panel.first_rect.height, 300.0);
        assert_eq!(panel.second_rect.height, 300.0);
    }

    #[test]
    fn split_panel_vertical_layout() {
        let mut panel = SplitPanel::vertical().with_ratio(0.5);
        panel.base.rect = Rect::new(0.0, 0.0, 400.0, 300.0);
        panel.compute_layout();

        // Available height = 300 - 4 (splitter) = 296
        assert!(panel.first_rect.height > 0.0);
        assert!(panel.second_rect.height > 0.0);
        assert_eq!(panel.splitter_rect.height, SPLITTER_SIZE);
        assert_eq!(panel.first_rect.width, 400.0);
        assert_eq!(panel.second_rect.width, 400.0);
    }

    #[test]
    fn split_panel_layout_splitter_position() {
        let mut panel = SplitPanel::horizontal().with_ratio(0.25);
        panel.base.rect = Rect::new(0.0, 0.0, 400.0, 300.0);
        panel.compute_layout();

        // Splitter should be after first pane
        assert_eq!(
            panel.splitter_rect.x,
            panel.first_rect.x + panel.first_rect.width
        );
        // Second pane should start after splitter
        assert_eq!(
            panel.second_rect.x,
            panel.splitter_rect.x + panel.splitter_rect.width
        );
    }

    // =========================================================================
    // Styling tests
    // =========================================================================

    #[test]
    fn split_panel_with_splitter_color() {
        let color = Color::new(0.5, 0.5, 0.5, 1.0);
        let panel = SplitPanel::horizontal().with_splitter_color(color);
        assert_eq!(panel.splitter_color, Some(color));
    }

    #[test]
    fn split_panel_with_splitter_hover_color() {
        let color = Color::new(0.7, 0.7, 0.7, 1.0);
        let panel = SplitPanel::horizontal().with_splitter_hover_color(color);
        assert_eq!(panel.splitter_hover_color, Some(color));
    }

    #[test]
    fn split_panel_with_background() {
        let color = Color::new(0.1, 0.1, 0.1, 1.0);
        let panel = SplitPanel::horizontal().with_background(color);
        assert_eq!(panel.background, Some(color));
    }

    // =========================================================================
    // State tests
    // =========================================================================

    #[test]
    fn split_panel_default_not_dragging() {
        let panel = SplitPanel::horizontal();
        assert!(!panel.is_dragging());
    }

    #[test]
    fn split_panel_set_children() {
        let mut panel = SplitPanel::horizontal();
        let h1 = WidgetHandle::new();
        let h2 = WidgetHandle::new();

        panel.set_first(Some(h1));
        panel.set_second(Some(h2));

        assert_eq!(panel.first(), Some(h1));
        assert_eq!(panel.second(), Some(h2));

        panel.set_first(None);
        assert_eq!(panel.first(), None);
    }

    // =========================================================================
    // Event tests
    // =========================================================================

    #[test]
    fn split_ratio_changed_event() {
        let event = SplitRatioChangedEvent {
            ratio: 0.4,
            old_ratio: 0.5,
        };
        assert_eq!(event.ratio, 0.4);
        assert_eq!(event.old_ratio, 0.5);
    }

    #[test]
    fn split_ratio_changed_event_clone() {
        let event = SplitRatioChangedEvent {
            ratio: 0.3,
            old_ratio: 0.5,
        };
        let cloned = event.clone();
        assert_eq!(cloned.ratio, event.ratio);
        assert_eq!(cloned.old_ratio, event.old_ratio);
    }

    // =========================================================================
    // Hit test tests
    // =========================================================================

    #[test]
    fn split_panel_splitter_hit_rect_horizontal() {
        let mut panel = SplitPanel::horizontal();
        panel.base.rect = Rect::new(0.0, 0.0, 400.0, 300.0);
        panel.compute_layout();

        let hit_rect = panel.splitter_hit_rect();
        // Hit rect should be wider than splitter for easier clicking
        assert!(hit_rect.width > panel.splitter_rect.width);
    }

    #[test]
    fn split_panel_splitter_hit_rect_vertical() {
        let mut panel = SplitPanel::vertical();
        panel.base.rect = Rect::new(0.0, 0.0, 400.0, 300.0);
        panel.compute_layout();

        let hit_rect = panel.splitter_hit_rect();
        // Hit rect should be taller than splitter for easier clicking
        assert!(hit_rect.height > panel.splitter_rect.height);
    }
}
