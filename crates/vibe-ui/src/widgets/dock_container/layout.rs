//! Layout computation for the dock container.
//!
//! This module handles computing the positions and sizes of all nodes
//! in the dock layout tree.

use std::collections::HashMap;

use crate::widget::Rect;

use super::types::{DockNode, DockSplitDirection, NodeLayout, PanelId, MAX_RATIO, MIN_RATIO};

/// Width of the splitter bar in pixels.
pub const SPLITTER_SIZE: f32 = 4.0;

/// Minimum size for a panel in pixels.
pub const MIN_PANEL_SIZE: f32 = 50.0;

/// Height of the tab bar for stacked panels.
pub const TAB_BAR_HEIGHT: f32 = 28.0;

/// Computes the layout for the entire dock tree.
///
/// # Arguments
///
/// * `root` - The root node of the dock tree
/// * `bounds` - The available bounds for the layout
///
/// # Returns
///
/// A `HashMap` mapping paths to their computed `NodeLayout`.
pub fn compute_layout(root: &DockNode, bounds: Rect) -> HashMap<Vec<bool>, NodeLayout> {
    let mut layouts = HashMap::new();
    compute_node_layout(root, bounds, vec![], &mut layouts);
    layouts
}

/// Recursively computes layout for a node and its children.
fn compute_node_layout(
    node: &DockNode,
    bounds: Rect,
    path: Vec<bool>,
    layouts: &mut HashMap<Vec<bool>, NodeLayout>,
) {
    let node_layout = match node {
        DockNode::Split {
            direction,
            ratio,
            first,
            second,
        } => {
            let (first_rect, splitter_rect, second_rect) =
                compute_split_rects(bounds, *direction, *ratio);

            // Compute child layouts
            let mut first_path = path.clone();
            first_path.push(true);
            compute_node_layout(first, first_rect, first_path, layouts);

            let mut second_path = path.clone();
            second_path.push(false);
            compute_node_layout(second, second_rect, second_path, layouts);

            NodeLayout {
                rect: bounds,
                splitter_rect: Some(splitter_rect),
                ..Default::default()
            }
        }
        DockNode::Stack { .. } => {
            // Tab bar at top, content below
            let tab_bar_rect = Rect::new(bounds.x, bounds.y, bounds.width, TAB_BAR_HEIGHT);
            let content_rect = Rect::new(
                bounds.x,
                bounds.y + TAB_BAR_HEIGHT,
                bounds.width,
                (bounds.height - TAB_BAR_HEIGHT).max(0.0),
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

    layouts.insert(path, node_layout);
}

/// Computes rectangles for a split node.
///
/// # Returns
///
/// A tuple of (`first_rect`, `splitter_rect`, `second_rect`).
pub fn compute_split_rects(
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

/// Finds the path to a panel in the tree.
///
/// # Arguments
///
/// * `node` - The node to search in
/// * `panel_id` - The panel ID to find
/// * `path` - The current path (accumulator)
///
/// # Returns
///
/// The path to the panel, or None if not found.
pub fn find_panel_path(node: &DockNode, panel_id: &str, path: Vec<bool>) -> Option<Vec<bool>> {
    match node {
        DockNode::Split { first, second, .. } => {
            let mut first_path = path.clone();
            first_path.push(true);
            if let Some(p) = find_panel_path(first, panel_id, first_path) {
                return Some(p);
            }

            let mut second_path = path;
            second_path.push(false);
            find_panel_path(second, panel_id, second_path)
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

/// Gets the panel bounds from a computed layout.
///
/// # Arguments
///
/// * `root` - The root node of the dock tree
/// * `panel_id` - The panel ID to get bounds for
/// * `layouts` - The computed layouts map
///
/// # Returns
///
/// The bounds for the panel, or None if not found.
#[allow(dead_code)] // Public API for querying dock panel positions
pub fn get_panel_bounds(
    root: &DockNode,
    panel_id: &str,
    layouts: &HashMap<Vec<bool>, NodeLayout>,
) -> Option<Rect> {
    let path = find_panel_path(root, panel_id, vec![])?;
    layouts.get(&path).map(|nl| nl.rect)
}

/// Gets the split direction at a given path in the tree.
pub fn get_split_direction_at_path(node: &DockNode, path: &[bool]) -> Option<DockSplitDirection> {
    get_direction_from_node(node, path, 0)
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
            get_direction_from_node(first, path, depth + 1)
        } else {
            get_direction_from_node(second, path, depth + 1)
        }
    } else {
        None
    }
}

/// Gets the split ratio at a given path in the tree.
pub fn get_split_ratio_at_path(node: &DockNode, path: &[bool]) -> Option<f32> {
    get_ratio_from_node(node, path, 0)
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
            get_ratio_from_node(first, path, depth + 1)
        } else {
            get_ratio_from_node(second, path, depth + 1)
        }
    } else {
        None
    }
}

/// Updates ratio in a node at the given path.
pub fn update_ratio_in_node(node: &mut DockNode, path: &[bool], delta: f32, depth: usize) {
    if depth >= path.len() {
        // We've reached the target node
        if let DockNode::Split { ratio, .. } = node {
            *ratio = (*ratio + delta).clamp(MIN_RATIO, MAX_RATIO);
        }
        return;
    }

    if let DockNode::Split { first, second, .. } = node {
        if path[depth] {
            update_ratio_in_node(first, path, delta, depth + 1);
        } else {
            update_ratio_in_node(second, path, delta, depth + 1);
        }
    }
}

/// Returns all panel IDs that are visible (not hidden in inactive tabs).
#[allow(dead_code)]
pub fn visible_panels(node: &DockNode) -> Vec<PanelId> {
    match node {
        DockNode::Split { first, second, .. } => {
            let mut panels = visible_panels(first);
            panels.extend(visible_panels(second));
            panels
        }
        DockNode::Stack {
            active_index,
            panels,
        } => {
            if let Some(panel) = panels.get(*active_index) {
                vec![panel.clone()]
            } else {
                vec![]
            }
        }
        DockNode::Leaf { panel } => vec![panel.clone()],
        DockNode::Empty => vec![],
    }
}
