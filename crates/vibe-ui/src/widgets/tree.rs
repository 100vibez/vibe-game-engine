//! Tree widget - displays hierarchical data with expand/collapse support.

use glam::Vec2;

use crate::draw::DrawContext;
use crate::event::{ButtonState, EventResponse, MouseButton, UiEvent};
use crate::impl_widget_base;
use crate::layout::LayoutStyle;
use crate::theme::Color;
use crate::widget::{EventContext, MeasureContext, Rect, Size, Widget, WidgetBase};

/// Unique identifier for a tree node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TreeNodeId(pub u64);

impl TreeNodeId {
    /// Creates a new tree node ID.
    pub fn new(id: u64) -> Self {
        Self(id)
    }
}

/// A node in a tree hierarchy.
#[derive(Debug, Clone)]
pub struct TreeNode {
    /// Unique identifier for this node.
    pub id: TreeNodeId,
    /// Display label for this node.
    pub label: String,
    /// Whether this node is expanded (shows children).
    pub expanded: bool,
    /// Child nodes.
    pub children: Vec<TreeNode>,
    /// Optional icon identifier (for custom rendering).
    pub icon: Option<String>,
}

impl TreeNode {
    /// Creates a new tree node with the given ID and label.
    pub fn new(id: impl Into<u64>, label: impl Into<String>) -> Self {
        Self {
            id: TreeNodeId::new(id.into()),
            label: label.into(),
            expanded: false,
            children: Vec::new(),
            icon: None,
        }
    }

    /// Sets whether this node is expanded.
    pub fn with_expanded(mut self, expanded: bool) -> Self {
        self.expanded = expanded;
        self
    }

    /// Adds a child node.
    pub fn with_child(mut self, child: TreeNode) -> Self {
        self.children.push(child);
        self
    }

    /// Sets the children of this node.
    pub fn with_children(mut self, children: Vec<TreeNode>) -> Self {
        self.children = children;
        self
    }

    /// Sets an optional icon identifier.
    pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    /// Returns `true` if this node has children.
    pub fn has_children(&self) -> bool {
        !self.children.is_empty()
    }

    /// Toggles the expanded state of this node.
    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
    }

    /// Recursively finds a node by ID.
    pub fn find(&self, id: TreeNodeId) -> Option<&TreeNode> {
        if self.id == id {
            return Some(self);
        }
        for child in &self.children {
            if let Some(found) = child.find(id) {
                return Some(found);
            }
        }
        None
    }

    /// Recursively finds a mutable node by ID.
    pub fn find_mut(&mut self, id: TreeNodeId) -> Option<&mut TreeNode> {
        if self.id == id {
            return Some(self);
        }
        for child in &mut self.children {
            if let Some(found) = child.find_mut(id) {
                return Some(found);
            }
        }
        None
    }
}

/// Event emitted when tree selection or expansion changes.
#[derive(Debug, Clone)]
pub enum TreeEvent {
    /// A node was selected.
    Selected(TreeNodeId),
    /// A node was expanded.
    Expanded(TreeNodeId),
    /// A node was collapsed.
    Collapsed(TreeNodeId),
}

/// A tree widget for displaying hierarchical data.
///
/// Supports expand/collapse functionality and single selection.
pub struct Tree {
    base: WidgetBase,
    /// Root nodes of the tree.
    pub nodes: Vec<TreeNode>,
    /// Currently selected node ID.
    selected: Option<TreeNodeId>,
    /// Pending events to be consumed.
    pending_events: Vec<TreeEvent>,
    /// Indentation per level in pixels.
    pub indent: f32,
    /// Row height in pixels.
    pub row_height: f32,
    /// Custom text color.
    pub text_color: Option<Color>,
    /// Custom selection background color.
    pub selection_color: Option<Color>,
    /// Custom hover background color.
    pub hover_color: Option<Color>,
    /// Currently hovered node ID.
    hovered: Option<TreeNodeId>,
}

impl Tree {
    /// Creates a new empty tree widget.
    pub fn new() -> Self {
        Self {
            base: WidgetBase::new("Tree").with_focusable(true),
            nodes: Vec::new(),
            selected: None,
            pending_events: Vec::new(),
            indent: 16.0,
            row_height: 24.0,
            text_color: None,
            selection_color: None,
            hover_color: None,
            hovered: None,
        }
    }

    /// Sets the layout style.
    pub fn with_layout(mut self, layout: LayoutStyle) -> Self {
        self.base.layout = layout;
        self
    }

    /// Sets the root nodes.
    pub fn with_nodes(mut self, nodes: Vec<TreeNode>) -> Self {
        self.nodes = nodes;
        self
    }

    /// Adds a root node.
    pub fn with_node(mut self, node: TreeNode) -> Self {
        self.nodes.push(node);
        self
    }

    /// Sets the indentation per level.
    pub fn with_indent(mut self, indent: f32) -> Self {
        self.indent = indent;
        self
    }

    /// Sets the row height.
    pub fn with_row_height(mut self, height: f32) -> Self {
        self.row_height = height;
        self
    }

    /// Sets the text color.
    pub fn with_text_color(mut self, color: Color) -> Self {
        self.text_color = Some(color);
        self
    }

    /// Sets the selection background color.
    pub fn with_selection_color(mut self, color: Color) -> Self {
        self.selection_color = Some(color);
        self
    }

    /// Sets the hover background color.
    pub fn with_hover_color(mut self, color: Color) -> Self {
        self.hover_color = Some(color);
        self
    }

    /// Returns the currently selected node ID.
    pub fn selected(&self) -> Option<TreeNodeId> {
        self.selected
    }

    /// Sets the selected node by ID.
    pub fn set_selected(&mut self, id: Option<TreeNodeId>) {
        self.selected = id;
    }

    /// Drains and returns pending events.
    pub fn take_events(&mut self) -> Vec<TreeEvent> {
        std::mem::take(&mut self.pending_events)
    }

    /// Returns `true` if there are pending events.
    pub fn has_events(&self) -> bool {
        !self.pending_events.is_empty()
    }

    /// Finds a node by ID in the tree.
    pub fn find_node(&self, id: TreeNodeId) -> Option<&TreeNode> {
        for node in &self.nodes {
            if let Some(found) = node.find(id) {
                return Some(found);
            }
        }
        None
    }

    /// Finds a mutable node by ID in the tree.
    pub fn find_node_mut(&mut self, id: TreeNodeId) -> Option<&mut TreeNode> {
        for node in &mut self.nodes {
            if let Some(found) = node.find_mut(id) {
                return Some(found);
            }
        }
        None
    }

    /// Expands the node with the given ID.
    pub fn expand(&mut self, id: TreeNodeId) {
        if let Some(node) = self.find_node_mut(id) {
            if !node.expanded && node.has_children() {
                node.expanded = true;
                self.pending_events.push(TreeEvent::Expanded(id));
            }
        }
    }

    /// Collapses the node with the given ID.
    pub fn collapse(&mut self, id: TreeNodeId) {
        if let Some(node) = self.find_node_mut(id) {
            if node.expanded {
                node.expanded = false;
                self.pending_events.push(TreeEvent::Collapsed(id));
            }
        }
    }

    /// Toggles the expanded state of the node with the given ID.
    pub fn toggle(&mut self, id: TreeNodeId) {
        if let Some(node) = self.find_node_mut(id) {
            if node.has_children() {
                node.expanded = !node.expanded;
                if node.expanded {
                    self.pending_events.push(TreeEvent::Expanded(id));
                } else {
                    self.pending_events.push(TreeEvent::Collapsed(id));
                }
            }
        }
    }

    /// Expands all nodes recursively.
    pub fn expand_all(&mut self) {
        fn expand_recursive(node: &mut TreeNode) {
            if node.has_children() {
                node.expanded = true;
                for child in &mut node.children {
                    expand_recursive(child);
                }
            }
        }
        for node in &mut self.nodes {
            expand_recursive(node);
        }
    }

    /// Collapses all nodes recursively.
    pub fn collapse_all(&mut self) {
        fn collapse_recursive(node: &mut TreeNode) {
            node.expanded = false;
            for child in &mut node.children {
                collapse_recursive(child);
            }
        }
        for node in &mut self.nodes {
            collapse_recursive(node);
        }
    }

    /// Counts the total visible rows (expanded nodes).
    fn count_visible_rows(&self) -> usize {
        fn count_recursive(node: &TreeNode) -> usize {
            let mut count = 1;
            if node.expanded {
                for child in &node.children {
                    count += count_recursive(child);
                }
            }
            count
        }
        self.nodes.iter().map(count_recursive).sum()
    }

    /// Finds which node is at the given Y position.
    fn node_at_y(&self, y: f32) -> Option<(TreeNodeId, usize, bool)> {
        let row = (y / self.row_height).floor() as usize;
        let mut current_row = 0;

        fn find_recursive(
            node: &TreeNode,
            target_row: usize,
            current: &mut usize,
            depth: usize,
        ) -> Option<(TreeNodeId, usize, bool)> {
            if *current == target_row {
                return Some((node.id, depth, node.has_children()));
            }
            *current += 1;

            if node.expanded {
                for child in &node.children {
                    if let Some(result) = find_recursive(child, target_row, current, depth + 1) {
                        return Some(result);
                    }
                }
            }
            None
        }

        for node in &self.nodes {
            if let Some(result) = find_recursive(node, row, &mut current_row, 0) {
                return Some(result);
            }
        }
        None
    }

    /// Checks if a click is on the expand/collapse arrow.
    fn is_arrow_click(&self, x: f32, depth: usize) -> bool {
        let arrow_start = depth as f32 * self.indent;
        let arrow_end = arrow_start + self.indent;
        x >= arrow_start && x < arrow_end
    }
}

impl Default for Tree {
    fn default() -> Self {
        Self::new()
    }
}

impl Widget for Tree {
    impl_widget_base!(Tree);

    fn measure(&self, _ctx: &MeasureContext) -> Size {
        let visible_rows = self.count_visible_rows();
        Size::new(200.0, visible_rows as f32 * self.row_height)
    }

    fn handle_event(&mut self, _ctx: &mut EventContext, event: &UiEvent) -> EventResponse {
        if !self.base.enabled {
            return EventResponse::Ignored;
        }

        match event {
            UiEvent::MouseMove { position } => {
                let rect = self.base.rect;
                if rect.contains(*position) {
                    let local_y = position.y - rect.y;
                    if let Some((id, _, _)) = self.node_at_y(local_y) {
                        self.hovered = Some(id);
                    } else {
                        self.hovered = None;
                    }
                    EventResponse::Handled
                } else {
                    self.hovered = None;
                    EventResponse::Ignored
                }
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
            } => {
                let rect = self.base.rect;
                if !rect.contains(*position) {
                    return EventResponse::Ignored;
                }

                let local_x = position.x - rect.x;
                let local_y = position.y - rect.y;

                if let Some((id, depth, has_children)) = self.node_at_y(local_y) {
                    // Check if clicking on the arrow
                    if has_children && self.is_arrow_click(local_x, depth) {
                        self.toggle(id);
                    } else {
                        // Select the node
                        if self.selected != Some(id) {
                            self.selected = Some(id);
                            self.pending_events.push(TreeEvent::Selected(id));
                        }
                    }
                    EventResponse::Handled
                } else {
                    EventResponse::Ignored
                }
            }

            UiEvent::FocusLost => {
                self.hovered = None;
                EventResponse::Handled
            }

            _ => EventResponse::Ignored,
        }
    }

    fn draw(&self, ctx: &mut DrawContext) {
        let rect = self.base.rect;
        let theme = ctx.theme;

        // Draw background
        ctx.rect(rect, theme.background_secondary);

        let text_color = self.text_color.unwrap_or(theme.foreground);
        let selection_color = self.selection_color.unwrap_or(theme.accent.with_alpha(0.3));
        let hover_color = self.hover_color.unwrap_or(theme.background_hover);
        let font_size = theme.font_size;

        let mut y_offset = 0.0;

        fn draw_node(
            tree: &Tree,
            node: &TreeNode,
            ctx: &mut DrawContext,
            rect: Rect,
            y_offset: &mut f32,
            depth: usize,
            text_color: Color,
            selection_color: Color,
            hover_color: Color,
            font_size: f32,
        ) {
            let row_rect = Rect::new(
                rect.x,
                rect.y + *y_offset,
                rect.width,
                tree.row_height,
            );

            // Draw selection background
            if tree.selected == Some(node.id) {
                ctx.rect(row_rect, selection_color);
            } else if tree.hovered == Some(node.id) {
                ctx.rect(row_rect, hover_color);
            }

            let indent_x = rect.x + (depth as f32 * tree.indent);

            // Draw expand/collapse arrow if has children
            if node.has_children() {
                let arrow = if node.expanded { "\u{25BC}" } else { "\u{25B6}" }; // Down/Right arrows
                let arrow_x = indent_x + tree.indent * 0.25;
                let arrow_y = row_rect.y + (tree.row_height - font_size) * 0.5;
                ctx.text(
                    arrow,
                    Vec2::new(arrow_x, arrow_y),
                    font_size * 0.7,
                    ctx.theme.foreground_secondary,
                );
            }

            // Draw label
            let label_x = indent_x + tree.indent;
            let label_y = row_rect.y + (tree.row_height - font_size) * 0.5;
            ctx.text(&node.label, Vec2::new(label_x, label_y), font_size, text_color);

            *y_offset += tree.row_height;

            // Draw children if expanded
            if node.expanded {
                for child in &node.children {
                    draw_node(
                        tree,
                        child,
                        ctx,
                        rect,
                        y_offset,
                        depth + 1,
                        text_color,
                        selection_color,
                        hover_color,
                        font_size,
                    );
                }
            }
        }

        for node in &self.nodes {
            draw_node(
                self,
                node,
                ctx,
                rect,
                &mut y_offset,
                0,
                text_color,
                selection_color,
                hover_color,
                font_size,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tree_node_creation() {
        let node = TreeNode::new(1u64, "Root")
            .with_expanded(true)
            .with_child(TreeNode::new(2u64, "Child 1"))
            .with_child(TreeNode::new(3u64, "Child 2"));

        assert_eq!(node.id, TreeNodeId::new(1));
        assert_eq!(node.label, "Root");
        assert!(node.expanded);
        assert_eq!(node.children.len(), 2);
        assert!(node.has_children());
    }

    #[test]
    fn tree_node_find() {
        let tree = TreeNode::new(1u64, "Root")
            .with_child(
                TreeNode::new(2u64, "Child")
                    .with_child(TreeNode::new(3u64, "Grandchild"))
            );

        assert!(tree.find(TreeNodeId::new(1)).is_some());
        assert!(tree.find(TreeNodeId::new(2)).is_some());
        assert!(tree.find(TreeNodeId::new(3)).is_some());
        assert!(tree.find(TreeNodeId::new(999)).is_none());
    }

    #[test]
    fn tree_widget_creation() {
        let tree = Tree::new()
            .with_node(TreeNode::new(1u64, "Item 1"))
            .with_node(TreeNode::new(2u64, "Item 2"));

        assert_eq!(tree.nodes.len(), 2);
        assert!(tree.selected().is_none());
    }

    #[test]
    fn tree_expand_collapse() {
        let mut tree = Tree::new()
            .with_node(
                TreeNode::new(1u64, "Root")
                    .with_child(TreeNode::new(2u64, "Child"))
            );

        // Initially collapsed
        assert!(!tree.nodes[0].expanded);

        // Expand
        tree.expand(TreeNodeId::new(1));
        assert!(tree.nodes[0].expanded);

        // Check event
        let events = tree.take_events();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], TreeEvent::Expanded(id) if id == TreeNodeId::new(1)));

        // Collapse
        tree.collapse(TreeNodeId::new(1));
        assert!(!tree.nodes[0].expanded);

        let events = tree.take_events();
        assert_eq!(events.len(), 1);
        assert!(matches!(events[0], TreeEvent::Collapsed(id) if id == TreeNodeId::new(1)));
    }

    #[test]
    fn tree_selection() {
        let mut tree = Tree::new()
            .with_node(TreeNode::new(1u64, "Item 1"))
            .with_node(TreeNode::new(2u64, "Item 2"));

        tree.set_selected(Some(TreeNodeId::new(1)));
        assert_eq!(tree.selected(), Some(TreeNodeId::new(1)));

        tree.set_selected(None);
        assert!(tree.selected().is_none());
    }

    #[test]
    fn tree_count_visible_rows() {
        let tree = Tree::new()
            .with_node(
                TreeNode::new(1u64, "Root")
                    .with_expanded(true)
                    .with_child(TreeNode::new(2u64, "Child 1"))
                    .with_child(TreeNode::new(3u64, "Child 2"))
            )
            .with_node(TreeNode::new(4u64, "Root 2"));

        // 1 expanded root + 2 children + 1 collapsed root = 4 visible rows
        assert_eq!(tree.count_visible_rows(), 4);
    }
}
