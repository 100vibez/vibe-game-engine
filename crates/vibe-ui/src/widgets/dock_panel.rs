//! `DockPanel` widget - a dockable panel layout system.
//!
//! `DockPanel` provides a flexible docking system where panels can be docked
//! to the left, right, top, bottom, or center of the container. Dock areas
//! are resizable via drag handles and can be split horizontally or vertically.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, MouseButton, UiEvent};
use crate::handle::WidgetHandle;
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, Rect, Size, Widget, WidgetBase};

/// Width of the splitter bar in pixels.
const SPLITTER_WIDTH: f32 = 4.0;

/// Minimum size for a dock zone in pixels.
const MIN_ZONE_SIZE: f32 = 50.0;

/// Hit detection margin for splitter bars.
const SPLITTER_HIT_MARGIN: f32 = 2.0;

/// The position where a panel can be docked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DockZone {
    /// Docked to the left edge.
    Left,
    /// Docked to the right edge.
    Right,
    /// Docked to the top edge.
    Top,
    /// Docked to the bottom edge.
    Bottom,
    /// Docked in the center (fills remaining space).
    Center,
}

impl DockZone {
    /// Returns all dock zones in order of layout priority.
    #[must_use]
    pub fn all() -> &'static [DockZone] {
        &[
            DockZone::Top,
            DockZone::Bottom,
            DockZone::Left,
            DockZone::Right,
            DockZone::Center,
        ]
    }

    /// Returns `true` if this zone uses a vertical splitter.
    #[must_use]
    pub fn is_vertical(&self) -> bool {
        matches!(self, DockZone::Left | DockZone::Right)
    }

    /// Returns `true` if this zone uses a horizontal splitter.
    #[must_use]
    pub fn is_horizontal(&self) -> bool {
        matches!(self, DockZone::Top | DockZone::Bottom)
    }
}

/// Orientation for splitting a dock zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDirection {
    /// Split horizontally (creates left/right panes).
    Horizontal,
    /// Split vertically (creates top/bottom panes).
    Vertical,
}

/// A split within a dock zone.
#[derive(Debug, Clone)]
pub struct DockSplit {
    /// The direction of the split.
    pub direction: SplitDirection,
    /// The ratio of space for the first pane (0.0 to 1.0).
    pub ratio: f32,
    /// Widgets in the first pane.
    pub first_pane: Vec<WidgetHandle>,
    /// Widgets in the second pane.
    pub second_pane: Vec<WidgetHandle>,
}

impl DockSplit {
    /// Creates a new split with equal panes.
    #[must_use]
    pub fn new(direction: SplitDirection) -> Self {
        Self {
            direction,
            ratio: 0.5,
            first_pane: Vec::new(),
            second_pane: Vec::new(),
        }
    }

    /// Sets the split ratio.
    #[must_use]
    pub fn with_ratio(mut self, ratio: f32) -> Self {
        self.ratio = ratio.clamp(0.1, 0.9);
        self
    }
}

/// Content of a dock zone - either direct widgets or a split.
#[derive(Debug, Clone)]
pub enum DockContent {
    /// Direct widget handles in this zone.
    Widgets(Vec<WidgetHandle>),
    /// A split dividing this zone.
    Split(Box<DockSplit>),
}

impl Default for DockContent {
    fn default() -> Self {
        DockContent::Widgets(Vec::new())
    }
}

/// Configuration for a single dock zone.
#[derive(Debug, Clone)]
pub struct DockZoneConfig {
    /// The zone this config applies to.
    pub zone: DockZone,
    /// Size of this zone in pixels (width for Left/Right, height for Top/Bottom).
    pub size: f32,
    /// Whether this zone is visible.
    pub visible: bool,
    /// The content of this zone.
    pub content: DockContent,
}

impl DockZoneConfig {
    /// Creates a new zone configuration.
    #[must_use]
    pub fn new(zone: DockZone, size: f32) -> Self {
        Self {
            zone,
            size,
            visible: true,
            content: DockContent::default(),
        }
    }

    /// Sets visibility.
    #[must_use]
    pub fn with_visible(mut self, visible: bool) -> Self {
        self.visible = visible;
        self
    }

    /// Adds a widget to this zone.
    #[must_use]
    pub fn with_widget(mut self, handle: WidgetHandle) -> Self {
        if let DockContent::Widgets(ref mut widgets) = self.content {
            widgets.push(handle);
        }
        self
    }

    /// Sets the content to a split.
    #[must_use]
    pub fn with_split(mut self, split: DockSplit) -> Self {
        self.content = DockContent::Split(Box::new(split));
        self
    }

    /// Returns `true` if this zone has any content.
    #[must_use]
    pub fn has_content(&self) -> bool {
        match &self.content {
            DockContent::Widgets(w) => !w.is_empty(),
            DockContent::Split(_) => true,
        }
    }
}

/// Which splitter is being dragged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
enum DragTarget {
    /// Dragging the main splitter between a zone and the rest.
    Zone(DockZone),
    /// Dragging a split splitter within a zone (future use).
    Split(DockZone),
}

/// A dockable panel layout widget.
///
/// `DockPanel` divides its area into five dock zones (Left, Right, Top, Bottom, Center).
/// Each zone can contain widgets and can be resized via drag handles.
///
/// # Layout Order
///
/// Zones are laid out in this order:
/// 1. Top (full width)
/// 2. Bottom (full width)
/// 3. Left (remaining height)
/// 4. Right (remaining height)
/// 5. Center (fills remaining space)
///
/// # Example
///
/// ```ignore
/// let dock = DockPanel::new()
///     .with_layout(LayoutStyle::new().width_percent(100.0).height_percent(100.0))
///     .with_zone(DockZoneConfig::new(DockZone::Left, 200.0).with_widget(sidebar))
///     .with_zone(DockZoneConfig::new(DockZone::Bottom, 150.0).with_widget(console))
///     .with_zone(DockZoneConfig::new(DockZone::Center, 0.0).with_widget(viewport));
/// ```
pub struct DockPanel {
    base: WidgetBase,

    /// Configuration for each zone.
    zones: [DockZoneConfig; 5],

    /// Computed rectangles for each zone.
    zone_rects: [Rect; 5],

    /// Computed rectangles for splitter bars.
    splitter_rects: [Option<Rect>; 4], // No splitter for center

    // Interaction state
    /// Which splitter is currently being dragged.
    dragging: Option<DragTarget>,
    /// Mouse position when drag started.
    drag_start_pos: Vec2,
    /// Zone size when drag started.
    drag_start_size: f32,
    /// Which splitter is being hovered.
    hover_splitter: Option<DragTarget>,

    // Styling
    /// Background color (None = use theme default).
    pub background: Option<Color>,
    /// Splitter bar color (None = use theme default).
    pub splitter_color: Option<Color>,
    /// Splitter hover color (None = use theme default).
    pub splitter_hover_color: Option<Color>,
}

impl DockPanel {
    /// Creates a new dock panel with default zones.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("DockPanel"),
            zones: [
                DockZoneConfig::new(DockZone::Top, 0.0).with_visible(false),
                DockZoneConfig::new(DockZone::Bottom, 0.0).with_visible(false),
                DockZoneConfig::new(DockZone::Left, 200.0).with_visible(false),
                DockZoneConfig::new(DockZone::Right, 200.0).with_visible(false),
                DockZoneConfig::new(DockZone::Center, 0.0), // Center always visible
            ],
            zone_rects: [Rect::ZERO; 5],
            splitter_rects: [None; 4],
            dragging: None,
            drag_start_pos: Vec2::ZERO,
            drag_start_size: 0.0,
            hover_splitter: None,
            background: None,
            splitter_color: None,
            splitter_hover_color: None,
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

    /// Sets the background color.
    #[must_use]
    pub fn with_background(mut self, color: Color) -> Self {
        self.background = Some(color);
        self
    }

    /// Sets the splitter color.
    #[must_use]
    pub fn with_splitter_color(mut self, color: Color) -> Self {
        self.splitter_color = Some(color);
        self
    }

    /// Configures a dock zone.
    #[must_use]
    pub fn with_zone(mut self, config: DockZoneConfig) -> Self {
        let idx = self.zone_index(config.zone);
        self.zones[idx] = config;
        self
    }

    /// Adds a widget to a specific zone.
    pub fn add_to_zone(&mut self, zone: DockZone, handle: WidgetHandle) {
        let idx = self.zone_index(zone);
        if let DockContent::Widgets(ref mut widgets) = self.zones[idx].content {
            widgets.push(handle);
        }
        self.zones[idx].visible = true;
    }

    /// Removes a widget from its zone.
    pub fn remove_from_zone(&mut self, zone: DockZone, handle: WidgetHandle) {
        let idx = self.zone_index(zone);
        if let DockContent::Widgets(ref mut widgets) = self.zones[idx].content {
            widgets.retain(|&h| h != handle);
            if widgets.is_empty() && zone != DockZone::Center {
                self.zones[idx].visible = false;
            }
        }
    }

    /// Moves a widget from one zone to another.
    pub fn move_to_zone(&mut self, handle: WidgetHandle, from: DockZone, to: DockZone) {
        self.remove_from_zone(from, handle);
        self.add_to_zone(to, handle);
    }

    /// Sets the size of a zone.
    pub fn set_zone_size(&mut self, zone: DockZone, size: f32) {
        let idx = self.zone_index(zone);
        self.zones[idx].size = size.max(MIN_ZONE_SIZE);
    }

    /// Gets the size of a zone.
    #[must_use]
    pub fn zone_size(&self, zone: DockZone) -> f32 {
        let idx = self.zone_index(zone);
        self.zones[idx].size
    }

    /// Sets zone visibility.
    pub fn set_zone_visible(&mut self, zone: DockZone, visible: bool) {
        let idx = self.zone_index(zone);
        self.zones[idx].visible = visible;
    }

    /// Returns whether a zone is visible.
    #[must_use]
    pub fn is_zone_visible(&self, zone: DockZone) -> bool {
        let idx = self.zone_index(zone);
        self.zones[idx].visible
    }

    /// Splits a zone into two panes.
    pub fn split_zone(&mut self, zone: DockZone, direction: SplitDirection, ratio: f32) {
        let idx = self.zone_index(zone);

        // Get existing widgets
        let existing = match &self.zones[idx].content {
            DockContent::Widgets(w) => w.clone(),
            DockContent::Split(_) => return, // Already split
        };

        // Create split with existing widgets in first pane
        let mut split = DockSplit::new(direction).with_ratio(ratio);
        split.first_pane = existing;

        self.zones[idx].content = DockContent::Split(Box::new(split));
    }

    /// Returns the computed rectangle for a zone.
    #[must_use]
    pub fn zone_rect(&self, zone: DockZone) -> Rect {
        let idx = self.zone_index(zone);
        self.zone_rects[idx]
    }

    /// Returns widgets in a zone.
    #[must_use]
    pub fn zone_widgets(&self, zone: DockZone) -> Vec<WidgetHandle> {
        let idx = self.zone_index(zone);
        match &self.zones[idx].content {
            DockContent::Widgets(w) => w.clone(),
            DockContent::Split(split) => {
                let mut all = split.first_pane.clone();
                all.extend(&split.second_pane);
                all
            }
        }
    }

    /// Returns the zone index for a `DockZone`.
    fn zone_index(&self, zone: DockZone) -> usize {
        match zone {
            DockZone::Top => 0,
            DockZone::Bottom => 1,
            DockZone::Left => 2,
            DockZone::Right => 3,
            DockZone::Center => 4,
        }
    }

    /// Returns the `DockZone` for an index.
    fn index_to_zone(&self, idx: usize) -> DockZone {
        match idx {
            0 => DockZone::Top,
            1 => DockZone::Bottom,
            2 => DockZone::Left,
            3 => DockZone::Right,
            _ => DockZone::Center,
        }
    }

    /// Computes the layout of all zones.
    fn compute_layout(&mut self) {
        let rect = self.base.rect;

        // Start with the full available area
        let mut remaining = rect;

        // Process zones in order: Top, Bottom, Left, Right, Center

        // Top zone
        if self.zones[0].visible && self.zones[0].size > 0.0 {
            let height = self.zones[0].size.min(remaining.height - MIN_ZONE_SIZE);
            self.zone_rects[0] = Rect::new(remaining.x, remaining.y, remaining.width, height);

            // Splitter below top zone
            self.splitter_rects[0] = Some(Rect::new(
                remaining.x,
                remaining.y + height,
                remaining.width,
                SPLITTER_WIDTH,
            ));

            remaining.y += height + SPLITTER_WIDTH;
            remaining.height -= height + SPLITTER_WIDTH;
        } else {
            self.zone_rects[0] = Rect::ZERO;
            self.splitter_rects[0] = None;
        }

        // Bottom zone
        if self.zones[1].visible && self.zones[1].size > 0.0 {
            let height = self.zones[1].size.min(remaining.height - MIN_ZONE_SIZE);
            self.zone_rects[1] = Rect::new(
                remaining.x,
                remaining.y + remaining.height - height,
                remaining.width,
                height,
            );

            // Splitter above bottom zone
            self.splitter_rects[1] = Some(Rect::new(
                remaining.x,
                remaining.y + remaining.height - height - SPLITTER_WIDTH,
                remaining.width,
                SPLITTER_WIDTH,
            ));

            remaining.height -= height + SPLITTER_WIDTH;
        } else {
            self.zone_rects[1] = Rect::ZERO;
            self.splitter_rects[1] = None;
        }

        // Left zone
        if self.zones[2].visible && self.zones[2].size > 0.0 {
            let width = self.zones[2].size.min(remaining.width - MIN_ZONE_SIZE);
            self.zone_rects[2] = Rect::new(remaining.x, remaining.y, width, remaining.height);

            // Splitter to the right of left zone
            self.splitter_rects[2] = Some(Rect::new(
                remaining.x + width,
                remaining.y,
                SPLITTER_WIDTH,
                remaining.height,
            ));

            remaining.x += width + SPLITTER_WIDTH;
            remaining.width -= width + SPLITTER_WIDTH;
        } else {
            self.zone_rects[2] = Rect::ZERO;
            self.splitter_rects[2] = None;
        }

        // Right zone
        if self.zones[3].visible && self.zones[3].size > 0.0 {
            let width = self.zones[3].size.min(remaining.width - MIN_ZONE_SIZE);
            self.zone_rects[3] = Rect::new(
                remaining.x + remaining.width - width,
                remaining.y,
                width,
                remaining.height,
            );

            // Splitter to the left of right zone
            self.splitter_rects[3] = Some(Rect::new(
                remaining.x + remaining.width - width - SPLITTER_WIDTH,
                remaining.y,
                SPLITTER_WIDTH,
                remaining.height,
            ));

            remaining.width -= width + SPLITTER_WIDTH;
        } else {
            self.zone_rects[3] = Rect::ZERO;
            self.splitter_rects[3] = None;
        }

        // Center zone gets remaining space
        self.zone_rects[4] = remaining;
    }

    /// Returns the splitter rectangle with hit margin for a zone.
    fn splitter_hit_rect(&self, zone: DockZone) -> Option<Rect> {
        let idx = self.zone_index(zone);
        if idx >= 4 {
            return None; // No splitter for center
        }

        self.splitter_rects[idx].map(|r| {
            if zone.is_horizontal() {
                // Expand vertically for horizontal splitters
                Rect::new(
                    r.x,
                    r.y - SPLITTER_HIT_MARGIN,
                    r.width,
                    r.height + SPLITTER_HIT_MARGIN * 2.0,
                )
            } else {
                // Expand horizontally for vertical splitters
                Rect::new(
                    r.x - SPLITTER_HIT_MARGIN,
                    r.y,
                    r.width + SPLITTER_HIT_MARGIN * 2.0,
                    r.height,
                )
            }
        })
    }

    /// Returns which splitter contains the given point.
    fn hit_test_splitter(&self, point: Vec2) -> Option<DragTarget> {
        // Check zone splitters in reverse order (front to back)
        for zone in [
            DockZone::Right,
            DockZone::Left,
            DockZone::Bottom,
            DockZone::Top,
        ] {
            if let Some(hit_rect) = self.splitter_hit_rect(zone) {
                if hit_rect.contains(point) {
                    return Some(DragTarget::Zone(zone));
                }
            }
        }
        None
    }

    /// Handles dragging a zone splitter.
    fn handle_zone_drag(&mut self, zone: DockZone, mouse_pos: Vec2) {
        let idx = self.zone_index(zone);
        let delta = mouse_pos - self.drag_start_pos;

        let new_size = match zone {
            DockZone::Top => self.drag_start_size + delta.y,
            DockZone::Bottom => self.drag_start_size - delta.y,
            DockZone::Left => self.drag_start_size + delta.x,
            DockZone::Right => self.drag_start_size - delta.x,
            DockZone::Center => return,
        };

        // Clamp size to reasonable bounds
        let max_size = match zone {
            DockZone::Top | DockZone::Bottom => self.base.rect.height * 0.8,
            DockZone::Left | DockZone::Right => self.base.rect.width * 0.8,
            DockZone::Center => return,
        };

        self.zones[idx].size = new_size.clamp(MIN_ZONE_SIZE, max_size);

        // Recompute layout
        self.compute_layout();
    }
}

impl Default for DockPanel {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for DockPanel {
    impl_widget_base!(DockPanel);

    fn measure(&self, _ctx: &crate::widget::MeasureContext) -> Size {
        // DockPanel typically fills available space
        Size::zero()
    }

    fn arrange(&mut self, _ctx: &crate::widget::ArrangeContext, bounds: Rect) {
        self.base.rect = bounds;
        self.compute_layout();
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseMove { position } => {
                // Handle dragging
                if let Some(drag_target) = self.dragging {
                    match drag_target {
                        DragTarget::Zone(zone) => {
                            self.handle_zone_drag(zone, *position);
                        }
                        DragTarget::Split(_zone) => {
                            // TODO: Handle split splitter drag
                        }
                    }
                    return EventResponse::Handled;
                }

                // Update hover state
                self.hover_splitter = self.hit_test_splitter(*position);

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
                        // Check if clicking on a splitter
                        if let Some(target) = self.hit_test_splitter(*position) {
                            self.dragging = Some(target);
                            self.drag_start_pos = *position;
                            self.drag_start_size = match target {
                                DragTarget::Zone(zone) => {
                                    let idx = self.zone_index(zone);
                                    self.zones[idx].size
                                }
                                DragTarget::Split(_) => 0.5, // Ratio
                            };
                            return EventResponse::Handled;
                        }
                    }
                    ButtonState::Released => {
                        if self.dragging.is_some() {
                            self.dragging = None;
                            return EventResponse::Handled;
                        }
                    }
                }
                EventResponse::Ignored
            }

            UiEvent::FocusLost => {
                self.dragging = None;
                self.hover_splitter = None;
                EventResponse::Ignored
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let theme = ctx.theme;

        // Draw background
        let bg_color = self.background.unwrap_or(theme.background);
        ctx.rect(self.base.rect, bg_color);

        // Draw zone backgrounds
        for (idx, zone_rect) in self.zone_rects.iter().enumerate() {
            if self.zones[idx].visible && zone_rect.width > 0.0 && zone_rect.height > 0.0 {
                ctx.rounded_rect(
                    *zone_rect,
                    theme.background_secondary,
                    theme.border_radius_small,
                );
            }
        }

        // Draw splitter bars
        let splitter_color = self.splitter_color.unwrap_or(theme.border);
        let splitter_hover_color = self
            .splitter_hover_color
            .unwrap_or(theme.foreground_secondary);

        for (idx, splitter_rect) in self.splitter_rects.iter().enumerate() {
            if let Some(rect) = splitter_rect {
                let zone = self.index_to_zone(idx);
                let is_hovered = self.hover_splitter == Some(DragTarget::Zone(zone));
                let is_dragging = self.dragging == Some(DragTarget::Zone(zone));

                let color = if is_dragging || is_hovered {
                    splitter_hover_color
                } else {
                    splitter_color
                };

                ctx.rect(*rect, color);
            }
        }
    }
}

/// Event emitted when a panel is moved between zones.
#[derive(Debug, Clone)]
pub struct DockPanelMoveEvent {
    /// The widget handle that was moved.
    pub handle: WidgetHandle,
    /// The zone it was moved from.
    pub from_zone: DockZone,
    /// The zone it was moved to.
    pub to_zone: DockZone,
}

/// Event emitted when a zone is resized.
#[derive(Debug, Clone)]
pub struct DockZoneResizeEvent {
    /// The zone that was resized.
    pub zone: DockZone,
    /// The new size.
    pub new_size: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    // =========================================================================
    // DockZone tests
    // =========================================================================

    #[test]
    fn dock_zone_all_returns_correct_order() {
        let zones = DockZone::all();
        assert_eq!(zones.len(), 5);
        assert_eq!(zones[0], DockZone::Top);
        assert_eq!(zones[1], DockZone::Bottom);
        assert_eq!(zones[2], DockZone::Left);
        assert_eq!(zones[3], DockZone::Right);
        assert_eq!(zones[4], DockZone::Center);
    }

    #[test]
    fn dock_zone_is_vertical() {
        assert!(DockZone::Left.is_vertical());
        assert!(DockZone::Right.is_vertical());
        assert!(!DockZone::Top.is_vertical());
        assert!(!DockZone::Bottom.is_vertical());
        assert!(!DockZone::Center.is_vertical());
    }

    #[test]
    fn dock_zone_is_horizontal() {
        assert!(DockZone::Top.is_horizontal());
        assert!(DockZone::Bottom.is_horizontal());
        assert!(!DockZone::Left.is_horizontal());
        assert!(!DockZone::Right.is_horizontal());
        assert!(!DockZone::Center.is_horizontal());
    }

    #[test]
    fn dock_zone_equality() {
        assert_eq!(DockZone::Left, DockZone::Left);
        assert_ne!(DockZone::Left, DockZone::Right);
    }

    #[test]
    fn dock_zone_hash() {
        use std::collections::HashSet;
        let mut set = HashSet::new();
        set.insert(DockZone::Left);
        set.insert(DockZone::Right);
        set.insert(DockZone::Left); // Duplicate
        assert_eq!(set.len(), 2);
    }

    // =========================================================================
    // SplitDirection tests
    // =========================================================================

    #[test]
    fn split_direction_equality() {
        assert_eq!(SplitDirection::Horizontal, SplitDirection::Horizontal);
        assert_ne!(SplitDirection::Horizontal, SplitDirection::Vertical);
    }

    // =========================================================================
    // DockSplit tests
    // =========================================================================

    #[test]
    fn dock_split_new() {
        let split = DockSplit::new(SplitDirection::Vertical);
        assert_eq!(split.direction, SplitDirection::Vertical);
        assert_eq!(split.ratio, 0.5);
        assert!(split.first_pane.is_empty());
        assert!(split.second_pane.is_empty());
    }

    #[test]
    fn dock_split_with_ratio() {
        let split = DockSplit::new(SplitDirection::Horizontal).with_ratio(0.3);
        assert_eq!(split.ratio, 0.3);
    }

    #[test]
    fn dock_split_with_ratio_clamped() {
        let split = DockSplit::new(SplitDirection::Horizontal).with_ratio(0.05);
        assert!(split.ratio >= 0.1);

        let split = DockSplit::new(SplitDirection::Horizontal).with_ratio(0.95);
        assert!(split.ratio <= 0.9);
    }

    #[test]
    fn dock_split_clone() {
        let split = DockSplit::new(SplitDirection::Vertical);
        let cloned = split.clone();
        assert_eq!(cloned.direction, split.direction);
        assert_eq!(cloned.ratio, split.ratio);
    }

    // =========================================================================
    // DockPanel tests
    // =========================================================================

    #[test]
    fn dock_panel_new() {
        let dock = DockPanel::new();
        assert!(!dock.is_zone_visible(DockZone::Left));
        assert!(!dock.is_zone_visible(DockZone::Right));
        assert!(!dock.is_zone_visible(DockZone::Top));
        assert!(!dock.is_zone_visible(DockZone::Bottom));
        assert!(dock.is_zone_visible(DockZone::Center));
    }

    #[test]
    fn dock_panel_default_has_invisible_zones() {
        let dock = DockPanel::new();
        assert!(!dock.is_zone_visible(DockZone::Left));
        assert!(!dock.is_zone_visible(DockZone::Right));
        assert!(!dock.is_zone_visible(DockZone::Top));
        assert!(!dock.is_zone_visible(DockZone::Bottom));
        // Center is always visible
        assert!(dock.is_zone_visible(DockZone::Center));
    }

    #[test]
    fn dock_panel_add_widget_makes_zone_visible() {
        let mut dock = DockPanel::new();
        let handle = WidgetHandle::new();

        dock.add_to_zone(DockZone::Left, handle);
        assert!(dock.is_zone_visible(DockZone::Left));
        assert!(dock.zone_widgets(DockZone::Left).contains(&handle));
    }

    #[test]
    fn dock_panel_add_multiple_widgets_to_zone() {
        let mut dock = DockPanel::new();
        let h1 = WidgetHandle::new();
        let h2 = WidgetHandle::new();

        dock.add_to_zone(DockZone::Left, h1);
        dock.add_to_zone(DockZone::Left, h2);

        let widgets = dock.zone_widgets(DockZone::Left);
        assert_eq!(widgets.len(), 2);
        assert!(widgets.contains(&h1));
        assert!(widgets.contains(&h2));
    }

    #[test]
    fn dock_panel_remove_widget_hides_empty_zone() {
        let mut dock = DockPanel::new();
        let handle = WidgetHandle::new();

        dock.add_to_zone(DockZone::Left, handle);
        assert!(dock.is_zone_visible(DockZone::Left));

        dock.remove_from_zone(DockZone::Left, handle);
        assert!(!dock.is_zone_visible(DockZone::Left));
    }

    #[test]
    fn dock_panel_remove_widget_keeps_zone_visible_if_others_remain() {
        let mut dock = DockPanel::new();
        let h1 = WidgetHandle::new();
        let h2 = WidgetHandle::new();

        dock.add_to_zone(DockZone::Left, h1);
        dock.add_to_zone(DockZone::Left, h2);

        dock.remove_from_zone(DockZone::Left, h1);
        assert!(dock.is_zone_visible(DockZone::Left));
    }

    #[test]
    fn dock_panel_zone_size() {
        let mut dock = DockPanel::new();

        dock.set_zone_size(DockZone::Left, 200.0);
        assert_eq!(dock.zone_size(DockZone::Left), 200.0);

        dock.set_zone_size(DockZone::Right, 300.0);
        assert_eq!(dock.zone_size(DockZone::Right), 300.0);
    }

    #[test]
    fn dock_panel_zone_size_clamped() {
        let mut dock = DockPanel::new();

        dock.set_zone_size(DockZone::Left, 10.0); // Below minimum
        assert!(dock.zone_size(DockZone::Left) >= MIN_ZONE_SIZE);
    }

    #[test]
    fn dock_panel_split_zone() {
        let mut dock = DockPanel::new();
        let handle = WidgetHandle::new();

        dock.add_to_zone(DockZone::Left, handle);
        dock.split_zone(DockZone::Left, SplitDirection::Vertical, 0.5);

        // Widget should still be accessible
        let widgets = dock.zone_widgets(DockZone::Left);
        assert!(widgets.contains(&handle));
    }

    #[test]
    fn dock_panel_with_splitter_color() {
        let color = Color::new(0.5, 0.5, 0.5, 1.0);
        let dock = DockPanel::new().with_splitter_color(color);
        assert_eq!(dock.splitter_color, Some(color));
    }

    #[test]
    fn dock_panel_with_background() {
        let color = Color::new(0.1, 0.1, 0.1, 1.0);
        let dock = DockPanel::new().with_background(color);
        assert_eq!(dock.background, Some(color));
    }

    #[test]
    fn dock_panel_zone_widgets_empty() {
        let dock = DockPanel::new();
        assert!(dock.zone_widgets(DockZone::Left).is_empty());
        assert!(dock.zone_widgets(DockZone::Right).is_empty());
        assert!(dock.zone_widgets(DockZone::Center).is_empty());
    }

    // =========================================================================
    // Event tests
    // =========================================================================

    #[test]
    fn dock_panel_move_event() {
        let event = DockPanelMoveEvent {
            handle: WidgetHandle::new(),
            from_zone: DockZone::Left,
            to_zone: DockZone::Right,
        };
        assert_eq!(event.from_zone, DockZone::Left);
        assert_eq!(event.to_zone, DockZone::Right);
    }

    #[test]
    fn dock_zone_resize_event() {
        let event = DockZoneResizeEvent {
            zone: DockZone::Left,
            new_size: 200.0,
        };
        assert_eq!(event.zone, DockZone::Left);
        assert_eq!(event.new_size, 200.0);
    }

    #[test]
    fn dock_panel_move_event_clone() {
        let event = DockPanelMoveEvent {
            handle: WidgetHandle::new(),
            from_zone: DockZone::Top,
            to_zone: DockZone::Bottom,
        };
        let cloned = event.clone();
        assert_eq!(cloned.from_zone, event.from_zone);
        assert_eq!(cloned.to_zone, event.to_zone);
    }
}
