//! Drawing routines for the dock container.
//!
//! This module handles rendering the dock layout tree including
//! splitters, tab bars, and panel borders.

use std::collections::HashMap;

use glam::Vec2;

use crate::draw::DrawContext;
use crate::theme::Color;
use crate::widget::Rect;

use super::types::{DockNode, DockSplitDirection, NodeLayout, SplitterId};

/// Styling options for dock container rendering.
#[derive(Debug, Clone, Default)]
pub struct DockContainerStyle {
    /// Background color (None = use theme default).
    pub background: Option<Color>,
    /// Splitter bar color (None = use theme default).
    pub splitter_color: Option<Color>,
    /// Splitter hover color (None = use theme default).
    pub splitter_hover_color: Option<Color>,
}

/// Draws the entire layout tree.
///
/// # Arguments
///
/// * `ctx` - The draw context
/// * `node` - The root node to draw
/// * `layouts` - The computed layouts map
/// * `style` - Styling options
/// * `hover_splitter` - The currently hovered splitter, if any
/// * `dragging_splitter` - The currently dragged splitter, if any
pub fn draw_layout_tree(
    ctx: &mut DrawContext,
    node: &DockNode,
    layouts: &HashMap<Vec<bool>, NodeLayout>,
    style: &DockContainerStyle,
    hover_splitter: Option<&SplitterId>,
    dragging_splitter: Option<&SplitterId>,
) {
    draw_node(
        ctx,
        node,
        vec![],
        layouts,
        style,
        hover_splitter,
        dragging_splitter,
    );
}

/// Draws a single node and its children.
fn draw_node(
    ctx: &mut DrawContext,
    node: &DockNode,
    path: Vec<bool>,
    layouts: &HashMap<Vec<bool>, NodeLayout>,
    style: &DockContainerStyle,
    hover_splitter: Option<&SplitterId>,
    dragging_splitter: Option<&SplitterId>,
) {
    let layout = match layouts.get(&path) {
        Some(l) => l,
        None => return,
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
            draw_node(
                ctx,
                first,
                first_path,
                layouts,
                style,
                hover_splitter,
                dragging_splitter,
            );

            let mut second_path = path.clone();
            second_path.push(false);
            draw_node(
                ctx,
                second,
                second_path,
                layouts,
                style,
                hover_splitter,
                dragging_splitter,
            );

            // Draw splitter
            if let Some(splitter_rect) = layout.splitter_rect {
                let is_hovered = hover_splitter.is_some_and(|s| s.path == path);
                let is_dragging = dragging_splitter.is_some_and(|s| s.path == path);

                let color = if is_hovered || is_dragging {
                    style
                        .splitter_hover_color
                        .unwrap_or(ctx.theme.foreground_secondary)
                } else {
                    style.splitter_color.unwrap_or(ctx.theme.border)
                };

                ctx.rect(splitter_rect, color);
                draw_splitter_grip(ctx, splitter_rect, *direction, color);
            }
        }
        DockNode::Stack {
            panels,
            active_index,
        } => {
            draw_stack_node(ctx, layout, panels, *active_index);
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

/// Draws a stack node (tabs).
fn draw_stack_node(
    ctx: &mut DrawContext,
    layout: &NodeLayout,
    panels: &[String],
    active_index: usize,
) {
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

            let is_active = i == active_index;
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

/// Draws grip lines on a splitter.
fn draw_splitter_grip(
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
