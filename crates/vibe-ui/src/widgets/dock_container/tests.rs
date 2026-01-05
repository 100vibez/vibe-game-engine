//! Tests for the dock container module.

use crate::handle::WidgetHandle;
use crate::theme::Color;

use super::types::*;
use super::DockContainer;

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
    assert_eq!(container.style.background, Some(color));
}

#[test]
fn dock_container_with_splitter_color() {
    let color = Color::new(0.5, 0.5, 0.5, 1.0);
    let container = DockContainer::new().with_splitter_color(color);
    assert_eq!(container.style.splitter_color, Some(color));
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
