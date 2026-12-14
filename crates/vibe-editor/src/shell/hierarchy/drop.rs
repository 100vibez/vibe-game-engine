//! Where dragged rows go (REQ-EDITOR-009, REQ-EDITOR-115): onto a row, which becomes their
//! parent and shows a frame, or between two rows, which shows a line where they will be.

use uuid::Uuid;

use super::super::theme::tokens;
use super::rows::Row;
use super::Action;

/// The entities carried by a drag that started on a row, in the order of the rows.
pub(super) struct DraggedEntities(pub Vec<Uuid>);

/// The part of a row's height, at its top and at its bottom, where a drop goes between rows.
const EDGE: f32 = 0.25;
/// The radius of the circle at the start of the line between rows.
const LINE_DOT_RADIUS: f32 = 3.0;

/// Where on a row a drop goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Zone {
    /// Before the row, under the same parent.
    Before,
    /// Into the row: it becomes the parent.
    Into,
    /// After the row: as its first child when its children are shown, else after it under
    /// the same parent.
    After,
}

impl Zone {
    /// The zone of a row of `rect` at the height `y`.
    pub(super) fn at(rect: egui::Rect, y: f32) -> Self {
        let t = (y - rect.top()) / rect.height();
        if t < EDGE {
            Self::Before
        } else if t > 1.0 - EDGE {
            Self::After
        } else {
            Self::Into
        }
    }
}

/// What a drag over the rows shows: a frame on a row or a line between rows.
pub(super) enum Indicator {
    Frame(egui::Rect),
    /// A line at the height `y`, starting at `x`.
    Line {
        x: f32,
        y: f32,
        right: f32,
    },
}

impl Indicator {
    pub(super) fn paint(&self, painter: &egui::Painter) {
        let stroke = egui::Stroke::new(tokens::SPACE_2, tokens::ACCENT);
        match *self {
            Self::Frame(rect) => {
                let inside = egui::StrokeKind::Inside;
                painter.rect_filled(
                    rect,
                    tokens::RADIUS_FIELD,
                    tokens::ACCENT.gamma_multiply(0.12),
                );
                painter.rect_stroke(rect, tokens::RADIUS_FIELD, stroke, inside);
            }
            Self::Line { x, y, right } => {
                let dot = egui::pos2(x + LINE_DOT_RADIUS, y);
                painter.circle_stroke(dot, LINE_DOT_RADIUS, stroke);
                let start = egui::pos2(x + 2.0 * LINE_DOT_RADIUS, y);
                painter.line_segment([start, egui::pos2(right, y)], stroke);
            }
        }
    }
}

/// The action of dropping `dragged` in `zone` of the row at `index` of `rows`.
pub(super) fn action(rows: &[Row], index: usize, zone: Zone, dragged: Vec<Uuid>) -> Action {
    let row = &rows[index];
    match zone {
        Zone::Into => Action::Reparent(dragged, Some(row.id)),
        Zone::Before => Action::Move(dragged, row.parent, Some(row.id)),
        Zone::After if row.expanded && row.has_children => {
            let child = index + 1;
            // The first child that is shown; a search may show none.
            let before = match rows.get(child) {
                Some(first) if first.depth == row.depth + 1 => {
                    let free = !dragged.contains(&first.id);
                    free.then_some(first.id)
                        .or_else(|| next_sibling(rows, child, &dragged))
                }
                _ => None,
            };
            Action::Move(dragged, Some(row.id), before)
        }
        Zone::After => {
            let before = next_sibling(rows, index, &dragged);
            Action::Move(dragged, row.parent, before)
        }
    }
}

/// The first row after the row at `index` that has the same parent and is not dragged:
/// rows deeper than it are under it, and a shallower row ends its siblings.
fn next_sibling(rows: &[Row], index: usize, dragged: &[Uuid]) -> Option<Uuid> {
    let depth = rows.get(index)?.depth;
    rows[index + 1..]
        .iter()
        .take_while(|row| row.depth >= depth)
        .filter(|row| row.depth == depth && !dragged.contains(&row.id))
        .map(|row| row.id)
        .next()
}

/// The parent that dropping in `zone` of `row` gives.
pub(super) fn new_parent(row: &Row, zone: Zone) -> Option<Uuid> {
    match zone {
        Zone::Into => Some(row.id),
        Zone::After if row.expanded && row.has_children => Some(row.id),
        Zone::Before | Zone::After => row.parent,
    }
}

/// What a drop in `zone` of the row at `rect`, `depth` levels deep, shows.
pub(super) fn indicator(row: &Row, rect: egui::Rect, zone: Zone) -> Indicator {
    let indent = |depth: usize| {
        let caret = tokens::ICON_SIZE;
        rect.left() + tokens::PANE_MARGIN_X + depth as f32 * tokens::TREE_INDENT + caret
    };
    let right = rect.right() - tokens::PANE_MARGIN_X;
    match zone {
        Zone::Into => Indicator::Frame(rect.shrink2(egui::vec2(tokens::SPACE_2, 1.0))),
        Zone::Before => Indicator::Line {
            x: indent(row.depth),
            y: rect.top(),
            right,
        },
        Zone::After => {
            let into = row.expanded && row.has_children;
            let depth = if into { row.depth + 1 } else { row.depth };
            Indicator::Line {
                x: indent(depth),
                y: rect.bottom(),
                right,
            }
        }
    }
}
