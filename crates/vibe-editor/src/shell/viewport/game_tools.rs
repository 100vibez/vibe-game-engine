//! The editor's tools over the picture of the game in the Viewport, while the editor has the
//! input (REQ-EDITOR-273, ADR-0130): the tools at the top left, the outline of the selection
//! and the gizmo on it where the game draws it, and a click that selects what the game draws
//! under the pointer.
//!
//! The editor has no depth of the game's picture, so the outline is the outline of the shape
//! that the selection covers in the picture, around what hides it too: the convex hull of
//! the corners of its meshes as the game's camera sees them.
//!
//! They see the picture through the camera of the game in the frame shown
//! ([`View::of_game`]); a drag sends its edits to the game as one in the editor's picture does.

use glam::Vec3;

use crate::session::EditorSession;

use super::{controls, tool_keys, View, ViewportState, SELECTION_COLOUR};

/// The width of the outline of the selection, in points.
const OUTLINE_WIDTH: f32 = 2.0;

/// Draws the tools over the game's picture in the pane of `response`, and carries out what the
/// pointer and the keys do with them.
pub(super) fn show(
    ui: &mut egui::Ui,
    response: &egui::Response,
    session: &mut EditorSession,
    state: &mut ViewportState,
) {
    let rect = response.rect;
    if session.take_camera_switch() {
        state.gizmo.stop(session);
    }
    controls::show_tools(ui, rect, session);
    let clicked = super::primary_click(response);
    let Some(view) = View::of_game(rect, session) else {
        // No camera of the game to draw the gizmo with: a drag in progress ends.
        state.gizmo.stop(session);
        return;
    };
    let alt = ui.input(|input| input.modifiers.alt);
    let outside = ui.input(|i| i.pointer.press_origin().is_some_and(|p| !rect.contains(p)));
    let on_handle = state
        .gizmo
        .interact(ui, response, &view, session, alt || outside);
    let over = ui.input(|i| i.pointer.hover_pos().is_some_and(|p| rect.contains(p)));
    if clicked && !alt && !on_handle {
        pick(ui, response, &view, session);
    }
    let flying = !state.gizmo.is_dragging() && steer(ui, response, session, &view);
    if over && !flying && response.hovered() && !ui.ctx().text_edit_focused() {
        tool_keys(ui, session);
    }
    let painter = ui.painter_at(rect);
    for points in session.game_outline_points() {
        paint_outline(&painter, &view, &points);
    }
    state.gizmo.paint(&painter, &view, session);
}

/// Move only the Play camera. The tools above always project through the displayed frame.
fn steer(
    ui: &egui::Ui,
    response: &egui::Response,
    session: &mut EditorSession,
    view: &View,
) -> bool {
    let Some(camera) = session.play_camera_mut() else {
        return false;
    };
    let flying = !camera.two_d && super::camera::fly(ui, response, camera);
    if camera.two_d {
        super::camera::input_2d(ui, response, view, camera);
    } else if !flying {
        super::camera::input(ui, response, camera);
    }
    if !flying
        && response.hovered()
        && !ui.ctx().text_edit_focused()
        && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::F))
    {
        session.focus_on_selection();
    }
    session.send_play_camera();
    flying
}

/// Draws the outline of what `points` cover in the picture; nothing when a point is behind
/// the camera.
fn paint_outline(painter: &egui::Painter, view: &View, points: &[Vec3]) {
    let seen: Option<Vec<egui::Pos2>> = points.iter().map(|point| view.project(*point)).collect();
    let Some(seen) = seen else {
        return;
    };
    let hull = convex_hull(seen);
    if hull.len() > 2 {
        let stroke = egui::Stroke::new(OUTLINE_WIDTH, SELECTION_COLOUR);
        painter.add(egui::Shape::closed_line(hull, stroke));
    }
}

/// The corners of the smallest convex polygon around `points`, counter-clockwise on the
/// screen, by Andrew's monotone chain (A. M. Andrew, 1979, Information Processing Letters).
fn convex_hull(mut points: Vec<egui::Pos2>) -> Vec<egui::Pos2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    points.dedup();
    if points.len() < 3 {
        return points;
    }
    let turn =
        |o: egui::Pos2, a: egui::Pos2, b: egui::Pos2| (a - o).x * (b - o).y - (a - o).y * (b - o).x;
    let mut hull: Vec<egui::Pos2> = Vec::with_capacity(points.len() + 1);
    for pass in [points.clone(), points.into_iter().rev().collect()] {
        let start = hull.len();
        for point in pass {
            while hull.len() >= start + 2
                && turn(hull[hull.len() - 2], hull[hull.len() - 1], point) <= 0.0
            {
                hull.pop();
            }
            hull.push(point);
        }
        hull.pop();
    }
    hull
}

/// Asks the game what is under the click, and selects it when the answer comes: alone, or
/// added to the selection or taken out of it with Ctrl (Cmd on macOS).
fn pick(ui: &egui::Ui, response: &egui::Response, view: &View, session: &mut EditorSession) {
    let Some(position) = response.interact_pointer_pos() else {
        return;
    };
    let toggle = ui.input(|input| input.modifiers.command);
    session.pick_in_game(view.ray(position), toggle);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_273_the_outline_goes_around_the_points_and_leaves_the_inner_ones_out() {
        let corners = [(0.0, 0.0), (4.0, 0.0), (4.0, 3.0), (0.0, 3.0)];
        let inner = [(2.0, 1.0), (1.0, 2.0), (4.0, 1.5), (2.0, 0.0)];
        let points = corners.iter().chain(&inner).map(|&(x, y)| egui::pos2(x, y));
        let hull = convex_hull(points.collect());
        assert_eq!(hull.len(), 4, "{hull:?}");
        for (x, y) in corners {
            assert!(hull.contains(&egui::pos2(x, y)), "{hull:?}");
        }
        assert_eq!(convex_hull(vec![egui::pos2(1.0, 1.0); 3]).len(), 1);
    }
}
