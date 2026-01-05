//! Splitter interaction handling for the dock container.
//!
//! This module handles hit testing and dragging of splitter bars.

use std::collections::HashMap;

use glam::Vec2;

use crate::widget::Rect;

use super::layout::SPLITTER_SIZE;
use super::types::{DockNode, DockSplitDirection, NodeLayout, SplitterId};

/// Hit detection margin for the splitter.
const SPLITTER_HIT_MARGIN: f32 = 2.0;

/// Returns the splitter hit-test rectangle with margin.
pub fn splitter_hit_rect(rect: Rect, direction: DockSplitDirection) -> Rect {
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
///
/// # Arguments
///
/// * `node` - The root node of the dock tree
/// * `pos` - The position to test
/// * `layouts` - The computed layouts map
///
/// # Returns
///
/// The splitter ID and direction if a splitter was hit.
pub fn hit_test_splitter(
    node: &DockNode,
    pos: Vec2,
    layouts: &HashMap<Vec<bool>, NodeLayout>,
) -> Option<(SplitterId, DockSplitDirection)> {
    hit_test_splitter_node(node, pos, vec![], layouts)
}

/// Recursively hit tests splitters in the tree.
fn hit_test_splitter_node(
    node: &DockNode,
    pos: Vec2,
    path: Vec<bool>,
    layouts: &HashMap<Vec<bool>, NodeLayout>,
) -> Option<(SplitterId, DockSplitDirection)> {
    match node {
        DockNode::Split {
            direction,
            first,
            second,
            ..
        } => {
            // Check this splitter
            if let Some(layout) = layouts.get(&path) {
                if let Some(splitter_rect) = layout.splitter_rect {
                    let hit_rect = splitter_hit_rect(splitter_rect, *direction);
                    if hit_rect.contains(pos) {
                        return Some((SplitterId { path: path.clone() }, *direction));
                    }
                }
            }

            // Check children
            let mut first_path = path.clone();
            first_path.push(true);
            if let Some(result) = hit_test_splitter_node(first, pos, first_path, layouts) {
                return Some(result);
            }

            let mut second_path = path;
            second_path.push(false);
            hit_test_splitter_node(second, pos, second_path, layouts)
        }
        _ => None,
    }
}

/// State for tracking a splitter drag operation.
#[derive(Debug, Clone)]
pub struct SplitterDragState {
    /// The splitter being dragged.
    pub splitter_id: SplitterId,
    /// Mouse position when drag started.
    pub start_pos: f32,
    /// Ratio when drag started.
    pub start_ratio: f32,
    /// Direction of the split.
    pub direction: DockSplitDirection,
}

impl SplitterDragState {
    /// Creates a new drag state.
    pub fn new(
        splitter_id: SplitterId,
        position: Vec2,
        ratio: f32,
        direction: DockSplitDirection,
    ) -> Self {
        let start_pos = match direction {
            DockSplitDirection::Horizontal => position.x,
            DockSplitDirection::Vertical => position.y,
        };
        Self {
            splitter_id,
            start_pos,
            start_ratio: ratio,
            direction,
        }
    }

    /// Calculates the new ratio based on current mouse position.
    ///
    /// # Arguments
    ///
    /// * `pos` - Current mouse position
    /// * `parent_bounds` - The bounds of the parent split node
    ///
    /// # Returns
    ///
    /// A tuple of (new_ratio, ratio_delta).
    pub fn calculate_new_ratio(&mut self, pos: Vec2, parent_bounds: Rect) -> (f32, f32) {
        let (mouse_coord, total_size) = match self.direction {
            DockSplitDirection::Horizontal => (pos.x, parent_bounds.width - SPLITTER_SIZE),
            DockSplitDirection::Vertical => (pos.y, parent_bounds.height - SPLITTER_SIZE),
        };

        if total_size <= 0.0 {
            return (self.start_ratio, 0.0);
        }

        let delta = (mouse_coord - self.start_pos) / total_size;
        let new_ratio = (self.start_ratio + delta).clamp(
            super::types::MIN_RATIO,
            super::types::MAX_RATIO,
        );
        let ratio_delta = new_ratio - self.start_ratio;

        // Update tracking state
        self.start_ratio = new_ratio;
        self.start_pos = mouse_coord;

        (new_ratio, ratio_delta)
    }
}

/// Hit tests for a tab in a stack node.
///
/// # Arguments
///
/// * `tab_bar_rect` - The tab bar rectangle
/// * `panels` - The panel IDs in the stack
/// * `pos` - The position to test
///
/// # Returns
///
/// The index of the tab that was hit, if any.
#[allow(dead_code)]
pub fn hit_test_tab(tab_bar_rect: Rect, panels: &[String], pos: Vec2) -> Option<usize> {
    if !tab_bar_rect.contains(pos) {
        return None;
    }

    let tab_width = 100.0f32.min(tab_bar_rect.width / panels.len().max(1) as f32);
    let relative_x = pos.x - tab_bar_rect.x;
    let tab_index = (relative_x / tab_width) as usize;

    if tab_index < panels.len() {
        Some(tab_index)
    } else {
        None
    }
}
