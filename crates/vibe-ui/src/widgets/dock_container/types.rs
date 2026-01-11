//! Data types for the dock container system.
//!
//! This module contains the core types used by the dock container:
//! - `DockSplitDirection` - Direction of splits (horizontal/vertical)
//! - `DockNode` - Tree node types (Split, Stack, Leaf, Empty)
//! - `DockLayout` - Root layout configuration
//! - `DockSide` - Docking sides for drop operations
//! - `DropZone` - Potential drop zones during drag-and-drop
//! - `FloatingPanel` / `FloatingBounds` - Undocked panel state

use serde::{Deserialize, Serialize};

use crate::widget::Rect;

/// Unique identifier for a panel.
pub type PanelId = String;

/// Default minimum ratio (10%).
pub const MIN_RATIO: f32 = 0.1;

/// Default maximum ratio (90%).
pub const MAX_RATIO: f32 = 0.9;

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
pub struct NodeLayout {
    /// Bounding rectangle for this node.
    pub rect: Rect,
    /// Splitter rectangle (for split nodes).
    pub splitter_rect: Option<Rect>,
    /// Tab bar rectangle (for stack nodes).
    pub tab_bar_rect: Option<Rect>,
    /// Content rectangle (for stack nodes, area below tab bar).
    pub content_rect: Option<Rect>,
}

/// Identifies a splitter in the layout tree.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitterId {
    /// Path through the tree to this splitter (sequence of first/second choices).
    pub path: Vec<bool>, // true = first child, false = second child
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
