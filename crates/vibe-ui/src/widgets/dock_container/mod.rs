//! `DockContainer` widget - a flexible docking panel system.
//!
//! `DockContainer` manages a binary tree of panels that can be split, tabbed,
//! and rearranged. It provides a flexible workspace layout system commonly
//! used in editors and IDEs.
//!
//! # Architecture
//!
//! The layout is represented as a binary tree where:
//! - **Split nodes** divide space horizontally or vertically
//! - **Stack nodes** group panels as tabs
//! - **Leaf nodes** contain a single panel
//!
//! # Example
//!
//! ```ignore
//! let layout = DockLayout {
//!     root: DockNode::Split {
//!         direction: DockSplitDirection::Horizontal,
//!         ratio: 0.25,
//!         first: Box::new(DockNode::Leaf { panel: "hierarchy".into() }),
//!         second: Box::new(DockNode::Leaf { panel: "viewport".into() }),
//!     },
//!     floating: vec![],
//! };
//!
//! let dock = DockContainer::new()
//!     .with_dock_layout(layout);
//! ```

mod drawing;
mod interaction;
mod layout;
pub mod types;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, CursorIcon, EventResponse, MouseButton, UiEvent};
use crate::handle::WidgetHandle;
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

use drawing::{draw_layout_tree, DockContainerStyle};
use interaction::{hit_test_splitter, SplitterDragState};
use layout::{
    compute_layout, find_panel_path, get_split_direction_at_path, get_split_ratio_at_path,
    update_ratio_in_node,
};

// Re-export public types
pub use types::{
    DockLayout, DockNode, DockSide, DockSplitChangedEvent, DockSplitDirection, DropZone,
    FloatingBounds, FloatingPanel, NodeLayout, PanelDockedEvent, PanelId, PanelUndockedEvent,
    SplitterId,
};

/// A flexible docking panel container widget.
///
/// `DockContainer` renders a binary tree layout of panels that can be:
/// - Split horizontally or vertically
/// - Grouped into tabs
/// - Rearranged via drag-and-drop (future)
///
/// # Layout Tree
///
/// The layout is represented as a binary tree (`DockNode`) where splits create
/// two children and stacks group panels as tabs. This allows for arbitrary
/// nested layouts.
///
/// # Example
///
/// ```ignore
/// // Create a layout: left panel (25%) | right area (75%)
/// let layout = DockLayout {
///     root: DockNode::horizontal_split(
///         DockNode::leaf("hierarchy"),
///         DockNode::vertical_split(
///             DockNode::leaf("viewport"),
///             DockNode::leaf("console"),
///             0.7,
///         ),
///         0.25,
///     ),
///     floating: vec![],
/// };
///
/// let dock = DockContainer::new()
///     .with_dock_layout(layout)
///     .with_layout_style(LayoutStyle::new().width_percent(100.0).height_percent(100.0));
/// ```
pub struct DockContainer {
    base: WidgetBase,

    /// The layout tree.
    layout: DockLayout,

    /// Mapping from panel IDs to widget handles.
    panel_widgets: HashMap<PanelId, WidgetHandle>,

    /// Computed layout information for each node (indexed by path).
    node_layouts: HashMap<Vec<bool>, NodeLayout>,

    /// Root node layout.
    root_layout: NodeLayout,

    // Interaction state
    /// Splitter drag state.
    drag_state: Option<SplitterDragState>,
    /// Which splitter is being hovered.
    hover_splitter: Option<SplitterId>,

    /// Panel being dragged for docking.
    #[allow(dead_code)]
    dragging_panel: Option<PanelId>,
    /// Current drop zone preview.
    #[allow(dead_code)]
    drop_preview: Option<DropZone>,

    // Styling
    pub(crate) style: DockContainerStyle,
}

impl DockContainer {
    /// Creates a new dock container with an empty layout.
    #[must_use]
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("DockContainer"),
            layout: DockLayout::new(),
            panel_widgets: HashMap::new(),
            node_layouts: HashMap::new(),
            root_layout: NodeLayout::default(),
            drag_state: None,
            hover_splitter: None,
            dragging_panel: None,
            drop_preview: None,
            style: DockContainerStyle::default(),
        }
    }

    /// Sets the layout style.
    #[must_use]
    pub fn with_layout_style(mut self, style: LayoutStyle) -> Self {
        self.base.layout = style;
        self
    }

    /// Sets the name for debugging.
    pub fn with_name(mut self, name: impl Into<String>) -> Self {
        self.base.name = name.into();
        self
    }

    /// Sets the dock layout.
    #[must_use]
    pub fn with_dock_layout(mut self, layout: DockLayout) -> Self {
        self.layout = layout;
        self
    }

    /// Sets the background color.
    #[must_use]
    pub fn with_background(mut self, color: Color) -> Self {
        self.style.background = Some(color);
        self
    }

    /// Sets the splitter color.
    #[must_use]
    pub fn with_splitter_color(mut self, color: Color) -> Self {
        self.style.splitter_color = Some(color);
        self
    }

    /// Sets the splitter hover color.
    #[must_use]
    pub fn with_splitter_hover_color(mut self, color: Color) -> Self {
        self.style.splitter_hover_color = Some(color);
        self
    }

    /// Returns a reference to the current layout.
    #[must_use]
    pub fn dock_layout(&self) -> &DockLayout {
        &self.layout
    }

    /// Returns a mutable reference to the current layout.
    pub fn dock_layout_mut(&mut self) -> &mut DockLayout {
        &mut self.layout
    }

    /// Sets the layout and recomputes.
    pub fn set_dock_layout(&mut self, layout: DockLayout) {
        self.layout = layout;
        self.recompute_layout();
    }

    /// Associates a widget handle with a panel ID.
    pub fn set_panel_widget(&mut self, panel_id: impl Into<PanelId>, handle: WidgetHandle) {
        let id = panel_id.into();
        self.panel_widgets.insert(id, handle);
        // Add to base.children for proper traversal
        if !self.base.children.contains(&handle) {
            self.base.children.push(handle);
        }
    }

    /// Removes a panel widget association.
    pub fn remove_panel_widget(&mut self, panel_id: &str) -> Option<WidgetHandle> {
        if let Some(handle) = self.panel_widgets.remove(panel_id) {
            self.base.children.retain(|&h| h != handle);
            Some(handle)
        } else {
            None
        }
    }

    /// Returns the widget handle for a panel ID.
    #[must_use]
    pub fn panel_widget(&self, panel_id: &str) -> Option<WidgetHandle> {
        self.panel_widgets.get(panel_id).copied()
    }

    /// Returns the computed bounds for a panel.
    #[must_use]
    pub fn panel_bounds(&self, panel_id: &str) -> Option<Rect> {
        let path = find_panel_path(&self.layout.root, panel_id, vec![])?;
        self.node_layouts.get(&path).map(|nl| nl.rect)
    }

    /// Recomputes the layout of all nodes.
    fn recompute_layout(&mut self) {
        self.root_layout = NodeLayout {
            rect: self.base.rect,
            ..Default::default()
        };
        self.node_layouts = compute_layout(&self.layout.root, self.base.rect);
    }

    /// Updates a split ratio by path.
    fn update_split_ratio(&mut self, path: &[bool], delta: f32) {
        update_ratio_in_node(&mut self.layout.root, path, delta, 0);
        self.recompute_layout();
    }

    /// Handles splitter drag.
    fn handle_splitter_drag(&mut self, pos: Vec2) {
        let Some(drag_state) = &mut self.drag_state else {
            return;
        };

        let path = drag_state.splitter_id.path.clone();

        // Get the parent node's bounds
        let parent_bounds = self
            .node_layouts
            .get(&path)
            .map_or(self.base.rect, |nl| nl.rect);

        let (_new_ratio, ratio_delta) = drag_state.calculate_new_ratio(pos, parent_bounds);
        self.update_split_ratio(&path, ratio_delta);
    }
}

impl Default for DockContainer {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for DockContainer {
    impl_widget_base!(DockContainer);

    fn measure(&self, _ctx: &MeasureContext) -> Size {
        // DockContainer typically fills available space
        Size::zero()
    }

    fn arrange(&mut self, _ctx: &crate::widget::ArrangeContext, bounds: Rect) {
        self.base.rect = bounds;
        self.recompute_layout();
    }

    fn child_bounds(&self, child: WidgetHandle) -> Option<Rect> {
        // Find which panel this child belongs to
        for (panel_id, &handle) in &self.panel_widgets {
            if handle == child {
                return self.panel_bounds(panel_id);
            }
        }
        None
    }

    fn cursor_icon(&self) -> CursorIcon {
        if let Some(ref drag_state) = self.drag_state {
            return match drag_state.direction {
                DockSplitDirection::Horizontal => CursorIcon::ResizeHorizontal,
                DockSplitDirection::Vertical => CursorIcon::ResizeVertical,
            };
        }

        if let Some(ref splitter_id) = self.hover_splitter {
            let direction = get_split_direction_at_path(&self.layout.root, &splitter_id.path);
            return match direction {
                Some(DockSplitDirection::Horizontal) => CursorIcon::ResizeHorizontal,
                Some(DockSplitDirection::Vertical) => CursorIcon::ResizeVertical,
                None => CursorIcon::Default,
            };
        }

        CursorIcon::Default
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseMove { position } => {
                if self.drag_state.is_some() {
                    self.handle_splitter_drag(*position);
                    return EventResponse::Handled;
                }

                // Update hover state
                self.hover_splitter =
                    hit_test_splitter(&self.layout.root, *position, &self.node_layouts)
                        .map(|(id, _)| id);

                EventResponse::Ignored
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state,
                position,
                modifiers: _,
            } => match state {
                ButtonState::Pressed => {
                    if let Some((splitter_id, direction)) =
                        hit_test_splitter(&self.layout.root, *position, &self.node_layouts)
                    {
                        let ratio = get_split_ratio_at_path(&self.layout.root, &splitter_id.path)
                            .unwrap_or(0.5);
                        self.drag_state = Some(SplitterDragState::new(
                            splitter_id,
                            *position,
                            ratio,
                            direction,
                        ));
                        return EventResponse::Handled;
                    }
                    EventResponse::Ignored
                }
                ButtonState::Released => {
                    if self.drag_state.is_some() {
                        self.drag_state = None;
                        return EventResponse::Handled;
                    }
                    EventResponse::Ignored
                }
            },

            UiEvent::FocusLost => {
                self.drag_state = None;
                self.hover_splitter = None;
                EventResponse::Ignored
            }

            UiEvent::HoverLeave => {
                self.hover_splitter = None;
                EventResponse::Ignored
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        // NOTE: We intentionally do NOT draw a full background here.
        // The viewport panel area needs to remain transparent so the 3D
        // content (grid, entities) rendered before the UI pass shows through.
        // Individual panels handle their own backgrounds as needed.

        let dragging = self.drag_state.as_ref().map(|s| &s.splitter_id);
        draw_layout_tree(
            ctx,
            &self.layout.root,
            &self.node_layouts,
            &self.style,
            self.hover_splitter.as_ref(),
            dragging,
        );
    }
}
