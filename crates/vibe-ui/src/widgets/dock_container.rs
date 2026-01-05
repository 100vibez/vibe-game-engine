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
//!     .with_layout(layout);
//! ```

use std::collections::HashMap;

use glam::Vec2;
use serde::{Deserialize, Serialize};

use crate::draw::DrawContext;
use crate::event::{ButtonState, CursorIcon, EventResponse, MouseButton, UiEvent};
use crate::handle::WidgetHandle;
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

/// Unique identifier for a panel.
pub type PanelId = String;

/// Width of the splitter bar in pixels.
const SPLITTER_SIZE: f32 = 4.0;

/// Minimum size for a panel in pixels.
const MIN_PANEL_SIZE: f32 = 50.0;

/// Hit detection margin for the splitter.
const SPLITTER_HIT_MARGIN: f32 = 2.0;

/// Default minimum ratio (10%).
const MIN_RATIO: f32 = 0.1;

/// Default maximum ratio (90%).
const MAX_RATIO: f32 = 0.9;

/// Direction of a split in the dock layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DockSplitDirection {
    /// Split horizontally (left | right).
    Horizontal,
    /// Split vertically (top | bottom).
    Vertical,
}

impl DockSplitDirection {
    /// Returns true if this is a horizontal split.
    #[must_use]
    pub fn is_horizontal(&self) -> bool {
        matches!(self, DockSplitDirection::Horizontal)
    }

    /// Returns true if this is a vertical split.
    #[must_use]
    pub fn is_vertical(&self) -> bool {
        matches!(self, DockSplitDirection::Vertical)
    }
}

/// A node in the dock layout tree.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DockNode {
    /// Split into two children.
    Split {
        /// Direction of the split.
        direction: DockSplitDirection,
        /// Position of splitter (0.0-1.0).
        ratio: f32,
        /// First (left/top) child.
        first: Box<DockNode>,
        /// Second (right/bottom) child.
        second: Box<DockNode>,
    },
    /// Multiple panels as tabs.
    Stack {
        /// Index of the active tab.
        active_index: usize,
        /// Panel IDs in the stack.
        panels: Vec<PanelId>,
    },
    /// Single panel.
    Leaf {
        /// The panel identifier.
        panel: PanelId,
    },
    /// Empty placeholder.
    #[default]
    Empty,
}

impl DockNode {
    /// Creates a new leaf node.
    pub fn leaf(panel: impl Into<PanelId>) -> Self {
        DockNode::Leaf {
            panel: panel.into(),
        }
    }

    /// Creates a new stack node with multiple panels.
    #[must_use]
    pub fn stack(panels: Vec<PanelId>) -> Self {
        DockNode::Stack {
            active_index: 0,
            panels,
        }
    }

    /// Creates a new horizontal split node.
    #[must_use]
    pub fn horizontal_split(first: DockNode, second: DockNode, ratio: f32) -> Self {
        DockNode::Split {
            direction: DockSplitDirection::Horizontal,
            ratio: ratio.clamp(MIN_RATIO, MAX_RATIO),
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    /// Creates a new vertical split node.
    #[must_use]
    pub fn vertical_split(first: DockNode, second: DockNode, ratio: f32) -> Self {
        DockNode::Split {
            direction: DockSplitDirection::Vertical,
            ratio: ratio.clamp(MIN_RATIO, MAX_RATIO),
            first: Box::new(first),
            second: Box::new(second),
        }
    }

    /// Returns true if this node is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        matches!(self, DockNode::Empty)
    }

    /// Returns true if this node is a leaf.
    #[must_use]
    pub fn is_leaf(&self) -> bool {
        matches!(self, DockNode::Leaf { .. })
    }

    /// Returns true if this node is a split.
    #[must_use]
    pub fn is_split(&self) -> bool {
        matches!(self, DockNode::Split { .. })
    }

    /// Returns true if this node is a stack.
    #[must_use]
    pub fn is_stack(&self) -> bool {
        matches!(self, DockNode::Stack { .. })
    }

    /// Returns all panel IDs in this subtree.
    #[must_use]
    pub fn panel_ids(&self) -> Vec<PanelId> {
        match self {
            DockNode::Split { first, second, .. } => {
                let mut ids = first.panel_ids();
                ids.extend(second.panel_ids());
                ids
            }
            DockNode::Stack { panels, .. } => panels.clone(),
            DockNode::Leaf { panel } => vec![panel.clone()],
            DockNode::Empty => vec![],
        }
    }

    /// Returns the number of panels in this subtree.
    #[must_use]
    pub fn panel_count(&self) -> usize {
        match self {
            DockNode::Split { first, second, .. } => first.panel_count() + second.panel_count(),
            DockNode::Stack { panels, .. } => panels.len(),
            DockNode::Leaf { .. } => 1,
            DockNode::Empty => 0,
        }
    }

    /// Finds a panel by ID and returns a reference to the containing node.
    #[must_use]
    pub fn find_panel(&self, panel_id: &str) -> Option<&DockNode> {
        match self {
            DockNode::Split { first, second, .. } => first
                .find_panel(panel_id)
                .or_else(|| second.find_panel(panel_id)),
            DockNode::Stack { panels, .. } => {
                if panels.iter().any(|p| p == panel_id) {
                    Some(self)
                } else {
                    None
                }
            }
            DockNode::Leaf { panel } => {
                if panel == panel_id {
                    Some(self)
                } else {
                    None
                }
            }
            DockNode::Empty => None,
        }
    }

    /// Removes a panel from the tree, returning true if found and removed.
    /// Also cleans up empty nodes.
    pub fn remove_panel(&mut self, panel_id: &str) -> bool {
        match self {
            DockNode::Split { first, second, .. } => {
                let removed_first = first.remove_panel(panel_id);
                let removed_second = second.remove_panel(panel_id);

                // Clean up empty children
                if first.is_empty() && !second.is_empty() {
                    *self = (**second).clone();
                } else if second.is_empty() && !first.is_empty() {
                    *self = (**first).clone();
                } else if first.is_empty() && second.is_empty() {
                    *self = DockNode::Empty;
                }

                removed_first || removed_second
            }
            DockNode::Stack {
                panels,
                active_index,
            } => {
                if let Some(idx) = panels.iter().position(|p| p == panel_id) {
                    panels.remove(idx);
                    if *active_index >= panels.len() && !panels.is_empty() {
                        *active_index = panels.len() - 1;
                    }
                    // Convert to leaf or empty based on remaining panels
                    if panels.is_empty() {
                        *self = DockNode::Empty;
                    } else if panels.len() == 1 {
                        *self = DockNode::Leaf {
                            panel: panels[0].clone(),
                        };
                    }
                    true
                } else {
                    false
                }
            }
            DockNode::Leaf { panel } => {
                if panel == panel_id {
                    *self = DockNode::Empty;
                    true
                } else {
                    false
                }
            }
            DockNode::Empty => false,
        }
    }
}

/// A floating (undocked) panel.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloatingPanel {
    /// The panel identifier.
    pub panel: PanelId,
    /// The bounds of the floating window.
    pub bounds: FloatingBounds,
}

/// Bounds for a floating panel.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct FloatingBounds {
    /// X position.
    pub x: f32,
    /// Y position.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl FloatingBounds {
    /// Creates new floating bounds.
    #[must_use]
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Converts to a Rect.
    #[must_use]
    pub fn to_rect(&self) -> Rect {
        Rect::new(self.x, self.y, self.width, self.height)
    }
}

/// Root layout configuration for the dock container.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DockLayout {
    /// The root node of the layout tree.
    pub root: DockNode,
    /// Floating panels outside the main layout.
    pub floating: Vec<FloatingPanel>,
}

impl DockLayout {
    /// Creates a new empty layout.
    #[must_use]
    pub fn new() -> Self {
        Self {
            root: DockNode::Empty,
            floating: Vec::new(),
        }
    }

    /// Creates a layout with a single panel.
    pub fn single(panel: impl Into<PanelId>) -> Self {
        Self {
            root: DockNode::leaf(panel),
            floating: Vec::new(),
        }
    }

    /// Returns all panel IDs in the layout.
    #[must_use]
    pub fn all_panels(&self) -> Vec<PanelId> {
        let mut ids = self.root.panel_ids();
        ids.extend(self.floating.iter().map(|f| f.panel.clone()));
        ids
    }
}

impl Default for DockLayout {
    fn default() -> Self {
        Self::new()
    }
}

/// Side for docking operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockSide {
    /// Left side.
    Left,
    /// Right side.
    Right,
    /// Top side.
    Top,
    /// Bottom side.
    Bottom,
    /// Center (creates tab).
    Center,
}

/// A potential drop zone during drag-and-drop.
#[derive(Debug, Clone)]
pub enum DropZone {
    /// Dock to the container edge.
    Edge {
        /// Which side.
        side: DockSide,
    },
    /// Split an existing panel.
    Split {
        /// Target panel to split.
        target: PanelId,
        /// Which side to dock on.
        side: DockSide,
    },
    /// Add as a tab to an existing panel or stack.
    Tab {
        /// Target panel or stack.
        target: PanelId,
    },
}

/// Computed layout information for a node.
#[derive(Debug, Clone, Default)]
struct NodeLayout {
    /// Bounding rectangle for this node.
    rect: Rect,
    /// Splitter rectangle (for split nodes).
    splitter_rect: Option<Rect>,
    /// Tab bar rectangle (for stack nodes).
    tab_bar_rect: Option<Rect>,
    /// Content rectangle (for stack nodes, area below tab bar).
    content_rect: Option<Rect>,
}

/// Identifies a splitter in the layout tree.
#[derive(Debug, Clone, PartialEq)]
struct SplitterId {
    /// Path through the tree to this splitter (sequence of first/second choices).
    path: Vec<bool>, // true = first child, false = second child
}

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
///     .with_layout(layout)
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
    /// Which splitter is being dragged.
    dragging_splitter: Option<SplitterId>,
    /// Mouse position when drag started.
    drag_start_pos: f32,
    /// Ratio when drag started.
    drag_start_ratio: f32,
    /// Which splitter is being hovered.
    hover_splitter: Option<SplitterId>,

    /// Panel being dragged for docking.
    #[allow(dead_code)]
    dragging_panel: Option<PanelId>,
    /// Current drop zone preview.
    #[allow(dead_code)]
    drop_preview: Option<DropZone>,

    // Styling
    /// Background color (None = use theme default).
    pub background: Option<Color>,
    /// Splitter bar color (None = use theme default).
    pub splitter_color: Option<Color>,
    /// Splitter hover color (None = use theme default).
    pub splitter_hover_color: Option<Color>,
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
            dragging_splitter: None,
            drag_start_pos: 0.0,
            drag_start_ratio: 0.0,
            hover_splitter: None,
            dragging_panel: None,
            drop_preview: None,
            background: None,
            splitter_color: None,
            splitter_hover_color: None,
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
        self.background = Some(color);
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
        self.compute_layout();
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
        // Find the path to this panel
        let path = self.find_panel_path(&self.layout.root, panel_id, vec![])?;
        self.node_layouts.get(&path).map(|nl| nl.rect)
    }

    /// Finds the path to a panel in the tree.
    fn find_panel_path(
        &self,
        node: &DockNode,
        panel_id: &str,
        path: Vec<bool>,
    ) -> Option<Vec<bool>> {
        match node {
            DockNode::Split { first, second, .. } => {
                let mut first_path = path.clone();
                first_path.push(true);
                if let Some(p) = self.find_panel_path(first, panel_id, first_path) {
                    return Some(p);
                }

                let mut second_path = path;
                second_path.push(false);
                self.find_panel_path(second, panel_id, second_path)
            }
            DockNode::Stack { panels, .. } => {
                if panels.iter().any(|p| p == panel_id) {
                    Some(path)
                } else {
                    None
                }
            }
            DockNode::Leaf { panel } => {
                if panel == panel_id {
                    Some(path)
                } else {
                    None
                }
            }
            DockNode::Empty => None,
        }
    }

    /// Computes the layout of all nodes.
    fn compute_layout(&mut self) {
        self.node_layouts.clear();
        self.root_layout = NodeLayout {
            rect: self.base.rect,
            ..Default::default()
        };
        self.compute_node_layout(&self.layout.root.clone(), self.base.rect, vec![]);
    }

    /// Recursively computes layout for a node.
    fn compute_node_layout(&mut self, node: &DockNode, bounds: Rect, path: Vec<bool>) {
        let node_layout = match node {
            DockNode::Split {
                direction,
                ratio,
                first,
                second,
            } => {
                let (first_rect, splitter_rect, second_rect) =
                    self.compute_split_rects(bounds, *direction, *ratio);

                // Compute child layouts
                let mut first_path = path.clone();
                first_path.push(true);
                self.compute_node_layout(first, first_rect, first_path);

                let mut second_path = path.clone();
                second_path.push(false);
                self.compute_node_layout(second, second_rect, second_path);

                NodeLayout {
                    rect: bounds,
                    splitter_rect: Some(splitter_rect),
                    ..Default::default()
                }
            }
            DockNode::Stack { .. } => {
                // Tab bar at top, content below
                let tab_height = 28.0;
                let tab_bar_rect = Rect::new(bounds.x, bounds.y, bounds.width, tab_height);
                let content_rect = Rect::new(
                    bounds.x,
                    bounds.y + tab_height,
                    bounds.width,
                    (bounds.height - tab_height).max(0.0),
                );

                NodeLayout {
                    rect: bounds,
                    tab_bar_rect: Some(tab_bar_rect),
                    content_rect: Some(content_rect),
                    ..Default::default()
                }
            }
            DockNode::Leaf { .. } => NodeLayout {
                rect: bounds,
                ..Default::default()
            },
            DockNode::Empty => NodeLayout {
                rect: bounds,
                ..Default::default()
            },
        };

        self.node_layouts.insert(path, node_layout);
    }

    /// Computes rectangles for a split node.
    fn compute_split_rects(
        &self,
        bounds: Rect,
        direction: DockSplitDirection,
        ratio: f32,
    ) -> (Rect, Rect, Rect) {
        match direction {
            DockSplitDirection::Horizontal => {
                let available = bounds.width - SPLITTER_SIZE;
                let first_width = (available * ratio).max(MIN_PANEL_SIZE);
                let second_width = (available - first_width).max(MIN_PANEL_SIZE);

                let first = Rect::new(bounds.x, bounds.y, first_width, bounds.height);
                let splitter = Rect::new(
                    bounds.x + first_width,
                    bounds.y,
                    SPLITTER_SIZE,
                    bounds.height,
                );
                let second = Rect::new(
                    bounds.x + first_width + SPLITTER_SIZE,
                    bounds.y,
                    second_width,
                    bounds.height,
                );

                (first, splitter, second)
            }
            DockSplitDirection::Vertical => {
                let available = bounds.height - SPLITTER_SIZE;
                let first_height = (available * ratio).max(MIN_PANEL_SIZE);
                let second_height = (available - first_height).max(MIN_PANEL_SIZE);

                let first = Rect::new(bounds.x, bounds.y, bounds.width, first_height);
                let splitter = Rect::new(
                    bounds.x,
                    bounds.y + first_height,
                    bounds.width,
                    SPLITTER_SIZE,
                );
                let second = Rect::new(
                    bounds.x,
                    bounds.y + first_height + SPLITTER_SIZE,
                    bounds.width,
                    second_height,
                );

                (first, splitter, second)
            }
        }
    }

    /// Returns the splitter hit-test rectangle with margin.
    fn splitter_hit_rect(&self, rect: Rect, direction: DockSplitDirection) -> Rect {
        match direction {
            DockSplitDirection::Horizontal => Rect::new(
                rect.x - SPLITTER_HIT_MARGIN,
                rect.y,
                rect.width + SPLITTER_HIT_MARGIN * 2.0,
                rect.height,
            ),
            DockSplitDirection::Vertical => Rect::new(
                rect.x,
                rect.y - SPLITTER_HIT_MARGIN,
                rect.width,
                rect.height + SPLITTER_HIT_MARGIN * 2.0,
            ),
        }
    }

    /// Hit tests for a splitter at the given position.
    fn hit_test_splitter(&self, pos: Vec2) -> Option<(SplitterId, DockSplitDirection)> {
        self.hit_test_splitter_node(&self.layout.root, pos, vec![])
    }

    /// Recursively hit tests splitters in the tree.
    fn hit_test_splitter_node(
        &self,
        node: &DockNode,
        pos: Vec2,
        path: Vec<bool>,
    ) -> Option<(SplitterId, DockSplitDirection)> {
        match node {
            DockNode::Split {
                direction,
                first,
                second,
                ..
            } => {
                // Check this splitter
                if let Some(layout) = self.node_layouts.get(&path) {
                    if let Some(splitter_rect) = layout.splitter_rect {
                        let hit_rect = self.splitter_hit_rect(splitter_rect, *direction);
                        if hit_rect.contains(pos) {
                            return Some((SplitterId { path: path.clone() }, *direction));
                        }
                    }
                }

                // Check children
                let mut first_path = path.clone();
                first_path.push(true);
                if let Some(result) = self.hit_test_splitter_node(first, pos, first_path) {
                    return Some(result);
                }

                let mut second_path = path;
                second_path.push(false);
                self.hit_test_splitter_node(second, pos, second_path)
            }
            _ => None,
        }
    }

    /// Updates a split ratio by path.
    fn update_split_ratio(&mut self, path: &[bool], delta: f32) {
        self.update_split_ratio_node(&mut self.layout.root.clone(), path, delta, 0);
        // Re-clone layout since we modified a clone
        // We need to do this properly - update the actual layout
        let mut layout = self.layout.clone();
        Self::update_ratio_in_node(&mut layout.root, path, delta, 0);
        self.layout = layout;
        self.compute_layout();
    }

    /// Updates ratio in a node at the given path.
    fn update_ratio_in_node(node: &mut DockNode, path: &[bool], delta: f32, depth: usize) {
        if depth >= path.len() {
            // We've reached the target node
            if let DockNode::Split { ratio, .. } = node {
                *ratio = (*ratio + delta).clamp(MIN_RATIO, MAX_RATIO);
            }
            return;
        }

        if let DockNode::Split { first, second, .. } = node {
            if path[depth] {
                Self::update_ratio_in_node(first, path, delta, depth + 1);
            } else {
                Self::update_ratio_in_node(second, path, delta, depth + 1);
            }
        }
    }

    /// Recursively update split ratio (stub for now).
    fn update_split_ratio_node(
        &self,
        _node: &mut DockNode,
        _path: &[bool],
        _delta: f32,
        _depth: usize,
    ) {
        // Handled by update_ratio_in_node
    }

    /// Handles splitter drag.
    fn handle_splitter_drag(&mut self, pos: Vec2, direction: DockSplitDirection) {
        // Clone the path to avoid borrow conflict
        let path = match &self.dragging_splitter {
            Some(splitter_id) => splitter_id.path.clone(),
            None => return,
        };

        // Get the parent node's bounds
        let parent_bounds = if path.is_empty() {
            self.base.rect
        } else {
            let parent_path: Vec<bool> = path.clone();
            self.node_layouts
                .get(&parent_path)
                .map_or(self.base.rect, |nl| nl.rect)
        };

        // Calculate new ratio based on mouse position
        let (mouse_coord, start, total_size) = match direction {
            DockSplitDirection::Horizontal => (
                pos.x,
                self.drag_start_pos,
                parent_bounds.width - SPLITTER_SIZE,
            ),
            DockSplitDirection::Vertical => (
                pos.y,
                self.drag_start_pos,
                parent_bounds.height - SPLITTER_SIZE,
            ),
        };

        if total_size <= 0.0 {
            return;
        }

        let delta = (mouse_coord - start) / total_size;
        let new_ratio = (self.drag_start_ratio + delta).clamp(MIN_RATIO, MAX_RATIO);
        let ratio_delta = new_ratio - self.drag_start_ratio;

        self.update_split_ratio(&path, ratio_delta);
        self.drag_start_ratio = new_ratio;
        self.drag_start_pos = mouse_coord;
    }

    /// Draws the layout tree recursively.
    #[allow(clippy::needless_pass_by_value)] // path is cloned for child recursion
    fn draw_node(&self, ctx: &mut DrawContext, node: &DockNode, path: Vec<bool>) {
        let Some(layout) = self.node_layouts.get(&path) else {
            return;
        };

        match node {
            DockNode::Split {
                direction,
                first,
                second,
                ..
            } => {
                // Draw children first
                let mut first_path = path.clone();
                first_path.push(true);
                self.draw_node(ctx, first, first_path);

                let mut second_path = path.clone();
                second_path.push(false);
                self.draw_node(ctx, second, second_path);

                // Draw splitter
                if let Some(splitter_rect) = layout.splitter_rect {
                    let is_hovered = self.hover_splitter.as_ref().is_some_and(|s| s.path == path);
                    let is_dragging = self
                        .dragging_splitter
                        .as_ref()
                        .is_some_and(|s| s.path == path);

                    let color = if is_hovered || is_dragging {
                        self.splitter_hover_color
                            .unwrap_or(ctx.theme.foreground_secondary)
                    } else {
                        self.splitter_color.unwrap_or(ctx.theme.border)
                    };

                    ctx.rect(splitter_rect, color);
                    self.draw_splitter_grip(ctx, splitter_rect, *direction, color);
                }
            }
            DockNode::Stack {
                panels,
                active_index,
            } => {
                // Draw tab bar background
                if let Some(tab_bar_rect) = layout.tab_bar_rect {
                    ctx.rect(tab_bar_rect, ctx.theme.background_secondary);

                    // Draw tabs
                    let tab_width = 100.0f32.min(tab_bar_rect.width / panels.len().max(1) as f32);
                    for (i, panel) in panels.iter().enumerate() {
                        let tab_rect = Rect::new(
                            tab_bar_rect.x + i as f32 * tab_width,
                            tab_bar_rect.y,
                            tab_width,
                            tab_bar_rect.height,
                        );

                        let is_active = i == *active_index;
                        let bg = if is_active {
                            ctx.theme.background
                        } else {
                            ctx.theme.background_secondary
                        };

                        ctx.rect(tab_rect, bg);

                        // Draw active tab indicator
                        if is_active {
                            let indicator_rect = Rect::new(
                                tab_rect.x,
                                tab_rect.y + tab_rect.height - 2.0,
                                tab_rect.width,
                                2.0,
                            );
                            ctx.rect(indicator_rect, ctx.theme.accent);
                        }

                        // Draw tab text
                        let font_size = 14.0;
                        let text_pos = Vec2::new(
                            tab_rect.x + 8.0,
                            tab_rect.y + (tab_rect.height - font_size) / 2.0,
                        );
                        ctx.text(panel, text_pos, font_size, ctx.theme.foreground);
                    }

                    // Draw tab bar bottom border
                    let border_rect = Rect::new(
                        tab_bar_rect.x,
                        tab_bar_rect.y + tab_bar_rect.height - 1.0,
                        tab_bar_rect.width,
                        1.0,
                    );
                    ctx.rect(border_rect, ctx.theme.border);
                }

                // Draw content area border
                if let Some(content_rect) = layout.content_rect {
                    ctx.rect_outline(content_rect, ctx.theme.border, 1.0);
                }
            }
            DockNode::Leaf { panel: _ } => {
                // Draw panel border
                ctx.rect_outline(layout.rect, ctx.theme.border, 1.0);
            }
            DockNode::Empty => {
                // Draw empty placeholder
                let empty_color = Color::new(
                    ctx.theme.background.r * 0.8,
                    ctx.theme.background.g * 0.8,
                    ctx.theme.background.b * 0.8,
                    0.5,
                );
                ctx.rect(layout.rect, empty_color);
            }
        }
    }

    /// Draws grip lines on a splitter.
    fn draw_splitter_grip(
        &self,
        ctx: &mut DrawContext,
        rect: Rect,
        direction: DockSplitDirection,
        base_color: Color,
    ) {
        let grip_color = Color::new(
            (base_color.r + 0.1).min(1.0),
            (base_color.g + 0.1).min(1.0),
            (base_color.b + 0.1).min(1.0),
            base_color.a,
        );

        match direction {
            DockSplitDirection::Horizontal => {
                let center_y = rect.y + rect.height / 2.0;
                let line_height = 20.0f32.min(rect.height * 0.5);
                let line_y = center_y - line_height / 2.0;
                let dot_x = rect.x + rect.width / 2.0 - 0.5;

                for i in 0..3 {
                    let dot_y = line_y + (i as f32) * 6.0;
                    if dot_y + 2.0 <= rect.y + rect.height {
                        ctx.rect(Rect::new(dot_x, dot_y, 1.0, 2.0), grip_color);
                    }
                }
            }
            DockSplitDirection::Vertical => {
                let center_x = rect.x + rect.width / 2.0;
                let line_width = 20.0f32.min(rect.width * 0.5);
                let line_x = center_x - line_width / 2.0;

                for i in 0..3 {
                    let dot_x = line_x + (i as f32) * 6.0;
                    if dot_x + 2.0 <= rect.x + rect.width {
                        ctx.rect(
                            Rect::new(dot_x, rect.y + rect.height / 2.0 - 0.5, 2.0, 1.0),
                            grip_color,
                        );
                    }
                }
            }
        }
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
        self.compute_layout();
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
        if let Some(ref splitter_id) = self.dragging_splitter {
            // Get the direction from the node at this path
            let direction = self.get_split_direction_at_path(&splitter_id.path);
            return match direction {
                Some(DockSplitDirection::Horizontal) => CursorIcon::ResizeHorizontal,
                Some(DockSplitDirection::Vertical) => CursorIcon::ResizeVertical,
                None => CursorIcon::Default,
            };
        }

        if let Some(ref splitter_id) = self.hover_splitter {
            let direction = self.get_split_direction_at_path(&splitter_id.path);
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
                if let Some(ref splitter_id) = self.dragging_splitter.clone() {
                    let direction = self
                        .get_split_direction_at_path(&splitter_id.path)
                        .unwrap_or(DockSplitDirection::Horizontal);
                    self.handle_splitter_drag(*position, direction);
                    return EventResponse::Handled;
                }

                // Update hover state
                self.hover_splitter = self.hit_test_splitter(*position).map(|(id, _)| id);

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
                        if let Some((splitter_id, direction)) = self.hit_test_splitter(*position) {
                            self.dragging_splitter = Some(splitter_id.clone());
                            self.drag_start_pos = match direction {
                                DockSplitDirection::Horizontal => position.x,
                                DockSplitDirection::Vertical => position.y,
                            };
                            // Get current ratio
                            self.drag_start_ratio = self
                                .get_split_ratio_at_path(&splitter_id.path)
                                .unwrap_or(0.5);
                            return EventResponse::Handled;
                        }
                    }
                    ButtonState::Released => {
                        if self.dragging_splitter.is_some() {
                            self.dragging_splitter = None;
                            return EventResponse::Handled;
                        }
                    }
                }
                EventResponse::Ignored
            }

            UiEvent::FocusLost => {
                self.dragging_splitter = None;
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

        // Draw the layout tree
        self.draw_node(ctx, &self.layout.root, vec![]);
    }
}

impl DockContainer {
    /// Gets the split direction at a given path.
    fn get_split_direction_at_path(&self, path: &[bool]) -> Option<DockSplitDirection> {
        Self::get_direction_from_node(&self.layout.root, path, 0)
    }

    /// Recursively finds the direction at a path.
    fn get_direction_from_node(
        node: &DockNode,
        path: &[bool],
        depth: usize,
    ) -> Option<DockSplitDirection> {
        if depth >= path.len() {
            if let DockNode::Split { direction, .. } = node {
                return Some(*direction);
            }
            return None;
        }

        if let DockNode::Split { first, second, .. } = node {
            if path[depth] {
                Self::get_direction_from_node(first, path, depth + 1)
            } else {
                Self::get_direction_from_node(second, path, depth + 1)
            }
        } else {
            None
        }
    }

    /// Gets the split ratio at a given path.
    fn get_split_ratio_at_path(&self, path: &[bool]) -> Option<f32> {
        Self::get_ratio_from_node(&self.layout.root, path, 0)
    }

    /// Recursively finds the ratio at a path.
    fn get_ratio_from_node(node: &DockNode, path: &[bool], depth: usize) -> Option<f32> {
        if depth >= path.len() {
            if let DockNode::Split { ratio, .. } = node {
                return Some(*ratio);
            }
            return None;
        }

        if let DockNode::Split { first, second, .. } = node {
            if path[depth] {
                Self::get_ratio_from_node(first, path, depth + 1)
            } else {
                Self::get_ratio_from_node(second, path, depth + 1)
            }
        } else {
            None
        }
    }
}

/// Event emitted when a panel is docked to a new location.
#[derive(Debug, Clone)]
pub struct PanelDockedEvent {
    /// The panel that was docked.
    pub panel: PanelId,
    /// Where it was docked.
    pub zone: DropZone,
}

/// Event emitted when a panel is undocked (made floating).
#[derive(Debug, Clone)]
pub struct PanelUndockedEvent {
    /// The panel that was undocked.
    pub panel: PanelId,
}

/// Event emitted when a split ratio changes.
#[derive(Debug, Clone)]
pub struct DockSplitChangedEvent {
    /// Path to the split that changed.
    pub path: Vec<bool>,
    /// New ratio.
    pub ratio: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    // =========================================================================
    // DockSplitDirection tests
    // =========================================================================

    #[test]
    fn dock_split_direction_is_horizontal() {
        assert!(DockSplitDirection::Horizontal.is_horizontal());
        assert!(!DockSplitDirection::Vertical.is_horizontal());
    }

    #[test]
    fn dock_split_direction_is_vertical() {
        assert!(DockSplitDirection::Vertical.is_vertical());
        assert!(!DockSplitDirection::Horizontal.is_vertical());
    }

    #[test]
    fn dock_split_direction_equality() {
        assert_eq!(
            DockSplitDirection::Horizontal,
            DockSplitDirection::Horizontal
        );
        assert_ne!(DockSplitDirection::Horizontal, DockSplitDirection::Vertical);
    }

    // =========================================================================
    // DockNode tests
    // =========================================================================

    #[test]
    fn dock_node_leaf() {
        let node = DockNode::leaf("test");
        assert!(node.is_leaf());
        assert!(!node.is_split());
        assert!(!node.is_stack());
        assert!(!node.is_empty());
    }

    #[test]
    fn dock_node_stack() {
        let node = DockNode::stack(vec!["a".into(), "b".into()]);
        assert!(node.is_stack());
        assert!(!node.is_leaf());
    }

    #[test]
    fn dock_node_split() {
        let node = DockNode::horizontal_split(DockNode::leaf("left"), DockNode::leaf("right"), 0.5);
        assert!(node.is_split());
        assert!(!node.is_leaf());
    }

    #[test]
    fn dock_node_empty() {
        let node = DockNode::Empty;
        assert!(node.is_empty());
    }

    #[test]
    fn dock_node_panel_ids_leaf() {
        let node = DockNode::leaf("test");
        let ids = node.panel_ids();
        assert_eq!(ids, vec!["test".to_string()]);
    }

    #[test]
    fn dock_node_panel_ids_stack() {
        let node = DockNode::stack(vec!["a".into(), "b".into()]);
        let ids = node.panel_ids();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&"a".to_string()));
        assert!(ids.contains(&"b".to_string()));
    }

    #[test]
    fn dock_node_panel_ids_split() {
        let node = DockNode::horizontal_split(DockNode::leaf("left"), DockNode::leaf("right"), 0.5);
        let ids = node.panel_ids();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&"left".to_string()));
        assert!(ids.contains(&"right".to_string()));
    }

    #[test]
    fn dock_node_panel_count() {
        let node = DockNode::horizontal_split(
            DockNode::stack(vec!["a".into(), "b".into()]),
            DockNode::leaf("c"),
            0.5,
        );
        assert_eq!(node.panel_count(), 3);
    }

    #[test]
    fn dock_node_find_panel() {
        let node = DockNode::horizontal_split(DockNode::leaf("left"), DockNode::leaf("right"), 0.5);
        assert!(node.find_panel("left").is_some());
        assert!(node.find_panel("right").is_some());
        assert!(node.find_panel("missing").is_none());
    }

    #[test]
    fn dock_node_remove_panel_leaf() {
        let mut node = DockNode::leaf("test");
        assert!(node.remove_panel("test"));
        assert!(node.is_empty());
    }

    #[test]
    fn dock_node_remove_panel_stack() {
        let mut node = DockNode::stack(vec!["a".into(), "b".into()]);
        assert!(node.remove_panel("a"));
        // Should convert to leaf with single panel
        if let DockNode::Leaf { panel } = &node {
            assert_eq!(panel, "b");
        } else {
            panic!("Expected leaf after removing from 2-panel stack");
        }
    }

    #[test]
    fn dock_node_remove_panel_split_cleanup() {
        let mut node =
            DockNode::horizontal_split(DockNode::leaf("left"), DockNode::leaf("right"), 0.5);
        assert!(node.remove_panel("left"));
        // Should collapse to just the right panel
        if let DockNode::Leaf { panel } = &node {
            assert_eq!(panel, "right");
        } else {
            panic!("Expected leaf after removing from split");
        }
    }

    #[test]
    fn dock_node_horizontal_split_ratio_clamped() {
        let node = DockNode::horizontal_split(
            DockNode::leaf("a"),
            DockNode::leaf("b"),
            0.05, // Below MIN_RATIO
        );
        if let DockNode::Split { ratio, .. } = node {
            assert!(ratio >= MIN_RATIO);
        }
    }

    #[test]
    fn dock_node_vertical_split_ratio_clamped() {
        let node = DockNode::vertical_split(
            DockNode::leaf("a"),
            DockNode::leaf("b"),
            0.95, // Above MAX_RATIO
        );
        if let DockNode::Split { ratio, .. } = node {
            assert!(ratio <= MAX_RATIO);
        }
    }

    // =========================================================================
    // DockLayout tests
    // =========================================================================

    #[test]
    fn dock_layout_new() {
        let layout = DockLayout::new();
        assert!(layout.root.is_empty());
        assert!(layout.floating.is_empty());
    }

    #[test]
    fn dock_layout_single() {
        let layout = DockLayout::single("viewport");
        if let DockNode::Leaf { panel } = &layout.root {
            assert_eq!(panel, "viewport");
        } else {
            panic!("Expected leaf");
        }
    }

    #[test]
    fn dock_layout_all_panels() {
        let mut layout = DockLayout::single("main");
        layout.floating.push(FloatingPanel {
            panel: "floating".into(),
            bounds: FloatingBounds::new(100.0, 100.0, 200.0, 150.0),
        });

        let panels = layout.all_panels();
        assert_eq!(panels.len(), 2);
        assert!(panels.contains(&"main".to_string()));
        assert!(panels.contains(&"floating".to_string()));
    }

    // =========================================================================
    // FloatingBounds tests
    // =========================================================================

    #[test]
    fn floating_bounds_to_rect() {
        let bounds = FloatingBounds::new(10.0, 20.0, 100.0, 80.0);
        let rect = bounds.to_rect();
        assert_eq!(rect.x, 10.0);
        assert_eq!(rect.y, 20.0);
        assert_eq!(rect.width, 100.0);
        assert_eq!(rect.height, 80.0);
    }

    // =========================================================================
    // DockContainer tests
    // =========================================================================

    #[test]
    fn dock_container_new() {
        let container = DockContainer::new();
        assert!(container.dock_layout().root.is_empty());
    }

    #[test]
    fn dock_container_with_layout() {
        let layout = DockLayout::single("test");
        let container = DockContainer::new().with_dock_layout(layout);
        assert!(container.dock_layout().root.is_leaf());
    }

    #[test]
    fn dock_container_set_panel_widget() {
        let mut container = DockContainer::new();
        let handle = WidgetHandle::new();
        container.set_panel_widget("test", handle);
        assert_eq!(container.panel_widget("test"), Some(handle));
    }

    #[test]
    fn dock_container_remove_panel_widget() {
        let mut container = DockContainer::new();
        let handle = WidgetHandle::new();
        container.set_panel_widget("test", handle);
        let removed = container.remove_panel_widget("test");
        assert_eq!(removed, Some(handle));
        assert_eq!(container.panel_widget("test"), None);
    }

    #[test]
    fn dock_container_with_background() {
        let color = Color::new(0.1, 0.1, 0.1, 1.0);
        let container = DockContainer::new().with_background(color);
        assert_eq!(container.background, Some(color));
    }

    #[test]
    fn dock_container_with_splitter_color() {
        let color = Color::new(0.5, 0.5, 0.5, 1.0);
        let container = DockContainer::new().with_splitter_color(color);
        assert_eq!(container.splitter_color, Some(color));
    }

    // =========================================================================
    // DockSide tests
    // =========================================================================

    #[test]
    fn dock_side_equality() {
        assert_eq!(DockSide::Left, DockSide::Left);
        assert_ne!(DockSide::Left, DockSide::Right);
    }

    // =========================================================================
    // Event tests
    // =========================================================================

    #[test]
    fn panel_docked_event() {
        let event = PanelDockedEvent {
            panel: "test".into(),
            zone: DropZone::Edge {
                side: DockSide::Left,
            },
        };
        assert_eq!(event.panel, "test");
    }

    #[test]
    fn panel_undocked_event() {
        let event = PanelUndockedEvent {
            panel: "test".into(),
        };
        assert_eq!(event.panel, "test");
    }

    #[test]
    fn dock_split_changed_event() {
        let event = DockSplitChangedEvent {
            path: vec![true, false],
            ratio: 0.3,
        };
        assert_eq!(event.path, vec![true, false]);
        assert_eq!(event.ratio, 0.3);
    }
}
