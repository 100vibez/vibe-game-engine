//! The rows in a scroll area, the space under them, and the empty states of the pane.
//!
//! Only the rows in view are laid out, so a scene of thousands of entities costs no more per
//! frame than the rows the pane can show.

use std::collections::HashSet;

use uuid::Uuid;
use vibe_scene::{ComponentTypes, SceneDocument};

use crate::session::EditorSession;

use super::super::assets::DraggedAsset;
use super::super::reveal::reveal;
use super::super::theme::{self, tokens};
use super::drop::DraggedEntities;
use super::kind::Kind;
use super::row::Tree;
use super::rows::Row;
use super::{empty, menu, Action, HierarchyState};

/// How far from the top or the bottom of the rows a drag scrolls them, in points.
const SCROLL_EDGE: f32 = tokens::ROW_HEIGHT;
/// How fast a drag at the edge scrolls, in points per frame.
const SCROLL_SPEED: f32 = 8.0;

/// Draws `rows`, the rows of the active scene, or the empty state that applies.
pub(super) fn show(
    ui: &mut egui::Ui,
    session: &EditorSession,
    state: &mut HierarchyState,
    rows: &[Row],
    actions: &mut Vec<Action>,
) {
    let Some(document) = session.active_document() else {
        return;
    };
    let can_paste = !session.clipboard().is_empty();
    if document.entities.is_empty() {
        let response = empty::empty_scene(ui);
        menu::attach(&response, None, can_paste, actions);
        accept_models(&response, actions);
        return;
    }
    if rows.is_empty() {
        if empty::no_match(ui, state.search.trim()) {
            state.search.clear();
        }
        return;
    }
    let search = state.search.trim().to_lowercase();
    let blocked = blocked(document, ui.ctx());
    let mut tree = Tree {
        rows,
        selection: session.selection(),
        focused: state.focused,
        search: &search,
        can_paste,
        blocked: &blocked,
        state,
        actions,
        drop: None,
    };
    scroll_area(ui, &mut tree);
    drag_label(ui.ctx(), document, session.component_types());
}

/// While rows are dragged, a label at the pointer says what is carried: the icon and the
/// name of the entity, or how many entities.
fn drag_label(ctx: &egui::Context, document: &SceneDocument, types: &ComponentTypes) {
    let Some(dragged) = egui::DragAndDrop::payload::<DraggedEntities>(ctx) else {
        return;
    };
    let (Some(pointer), Some(first)) = (ctx.pointer_interact_pos(), dragged.0.first()) else {
        return;
    };
    let Some(entity) = document.get_entity(*first) else {
        return;
    };
    let text = match dragged.0.len() {
        1 => entity.name.clone(),
        count => format!("{count} entities"),
    };
    let kind = Kind::of(entity, types);
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("hierarchy_drag"));
    let painter = ctx.layer_painter(layer);
    let font = egui::FontId::proportional(theme::BODY_SIZE);
    let galley = painter.layout_no_wrap(text, font, tokens::TEXT_PRIMARY);
    let padding = egui::vec2(tokens::SPACE_8, tokens::SPACE_4);
    let icon_room = tokens::ICON_SIZE + tokens::SPACE_6;
    let size = galley.size() + egui::vec2(icon_room, 0.0) + 2.0 * padding;
    let rect = egui::Rect::from_min_size(pointer + egui::vec2(tokens::SPACE_16, 0.0), size);
    let radius = tokens::RADIUS_FIELD;
    painter.rect_filled(rect, radius, tokens::BG_RAISED);
    let outline = egui::Stroke::new(1.0, tokens::LINE_STRONG);
    painter.rect_stroke(rect, radius, outline, egui::StrokeKind::Inside);
    let icon_at = egui::pos2(rect.left() + padding.x, rect.center().y);
    let icon_font = theme::icon_font(tokens::ICON_SIZE, false);
    let align = egui::Align2::LEFT_CENTER;
    painter.text(icon_at, align, kind.icon(), icon_font, kind.colour());
    let text_at = egui::pos2(
        icon_at.x + icon_room,
        rect.center().y - galley.size().y / 2.0,
    );
    painter.galley(text_at, galley, tokens::TEXT_PRIMARY);
}

fn scroll_area(ui: &mut egui::Ui, tree: &mut Tree<'_>) {
    let scroll = egui::ScrollArea::vertical()
        .id_salt("hierarchy_rows")
        .auto_shrink(false);
    scroll.show_viewport(ui, |ui, viewport| {
        let count = tree.rows.len();
        let rows_height = count as f32 * tokens::ROW_HEIGHT;
        // Room under the last row to drop on and to click in.
        let height = (rows_height + tokens::ROW_HEIGHT).max(viewport.height());
        let (_, content) = ui.allocate_space(egui::vec2(ui.available_width(), height));
        let row_rect = |index: usize| {
            let top = content.top() + index as f32 * tokens::ROW_HEIGHT;
            egui::Rect::from_min_size(
                egui::pos2(content.left(), top),
                egui::vec2(content.width(), tokens::ROW_HEIGHT),
            )
        };
        let first = (viewport.min.y / tokens::ROW_HEIGHT).floor().max(0.0) as usize;
        let last = ((viewport.max.y / tokens::ROW_HEIGHT).ceil() as usize).min(count);
        for index in first..last {
            tree.row(ui, index, row_rect(index));
        }
        let below = content.with_min_y(content.top() + rows_height);
        tree.empty_area(ui, below);
        tree.paint_drop(ui);
        if let Some((id, how)) = tree.state.scroll_to.take() {
            if let Some(index) = tree.rows.iter().position(|row| row.id == id) {
                reveal(ui, row_rect(index), how);
            }
        }
        let room = (viewport.min.y > 0.0, viewport.max.y < height);
        scroll_while_dragging(ui, room);
    });
}

/// While rows are dragged near the top or the bottom of the pane, the rows scroll, so that
/// a drop can reach every row. `room` says whether there are rows above and below the view.
fn scroll_while_dragging(ui: &egui::Ui, (above, below): (bool, bool)) {
    if !egui::DragAndDrop::has_payload_of_type::<DraggedEntities>(ui.ctx()) {
        return;
    }
    let Some(pointer) = ui.ctx().pointer_interact_pos() else {
        return;
    };
    let visible = ui.clip_rect();
    if !visible.x_range().contains(pointer.x) {
        return;
    }
    let delta = if above && pointer.y < visible.top() + SCROLL_EDGE {
        SCROLL_SPEED
    } else if below && pointer.y > visible.bottom() - SCROLL_EDGE {
        -SCROLL_SPEED
    } else {
        return;
    };
    ui.scroll_with_delta(egui::vec2(0.0, delta));
    ui.ctx().request_repaint();
}

/// The entities that what is dragged cannot go under: the dragged entities and everything
/// under them. Empty while nothing is dragged.
fn blocked(document: &SceneDocument, ctx: &egui::Context) -> HashSet<Uuid> {
    let Some(dragged) = egui::DragAndDrop::payload::<DraggedEntities>(ctx) else {
        return HashSet::new();
    };
    let dragged: HashSet<Uuid> = dragged.0.iter().copied().collect();
    let under_dragged = |id: Uuid| {
        let mut current = Some(id);
        // A chain is no longer than the scene; the limit ends a chain that is a circle.
        for _ in 0..=document.entities.len() {
            let Some(at) = current else {
                return false;
            };
            if dragged.contains(&at) {
                return true;
            }
            current = document.get_entity(at).and_then(|entity| entity.parent);
        }
        false
    };
    let ids = document.entities.iter().map(|entity| entity.id);
    ids.filter(|&id| under_dragged(id)).collect()
}

/// A model dropped from the Assets pane becomes a root entity at the origin of the scene.
pub(super) fn accept_models(response: &egui::Response, actions: &mut Vec<Action>) {
    // Taking a payload takes it whatever its type, so the type is asked first.
    if !egui::DragAndDrop::has_payload_of_type::<DraggedAsset>(&response.ctx) {
        return;
    }
    let Some(asset) = response.dnd_release_payload::<DraggedAsset>() else {
        return;
    };
    if let DraggedAsset::Model(path) = asset.as_ref() {
        actions.push(Action::AddModel(path.clone()));
    }
}
