//! The axis gizmo at the top right of the viewport: the axes of the world as the camera sees
//! them. A click on the end of an axis looks along it, a click on the centre switches the
//! projection, a drag orbits (REQ-EDITOR-143).

use egui::{Color32, Pos2, Rect, Role, Sense, Ui, WidgetInfo};
use glam::Vec3;

use crate::session::EditorSession;
use crate::shell::theme::semibold;
use crate::shell::theme::tokens::{AXIS_X, AXIS_Y, AXIS_Z, SCRIM, TEXT_ON_KIND, TEXT_PRIMARY};
use crate::viewport::AxisView;

use super::controls::{bar, MARGIN};

/// The radius of the circle of the gizmo, in points.
pub(super) const RADIUS: f32 = 40.0;
/// The length of an axis from the centre.
const ARM: f32 = 27.0;
/// The radius of the disc at the end of a positive axis.
const POSITIVE: f32 = 8.0;
/// The radius of the ring at the end of a negative axis.
const NEGATIVE: f32 = 6.0;
/// How far from the centre a click switches the projection.
const CENTRE: f32 = 8.0;
/// The orbit per point of a drag, as Alt and the left button (REQ-EDITOR-004).
const ORBIT_SENSITIVITY: f32 = 0.01;
/// How much lighter an end under the pointer is.
const HOVER_LIGHTEN: f32 = 0.35;

/// One end of an axis as the camera sees it.
struct End {
    /// The direction in the world.
    axis: Vec3,
    letter: &'static str,
    colour: Color32,
    /// Where it is on the screen.
    at: Pos2,
    /// How near to the camera it points: the nearer are drawn last.
    depth: f32,
}

impl End {
    fn positive(&self) -> bool {
        self.axis.max_element() > 0.0
    }

    fn radius(&self) -> f32 {
        if self.positive() {
            POSITIVE
        } else {
            NEGATIVE
        }
    }
}

/// The centre of the gizmo in the pane `rect`: under the row of controls, at the right.
pub(super) fn centre(rect: Rect) -> Pos2 {
    let top = bar(rect).bottom() + MARGIN;
    Pos2::new(rect.right() - MARGIN - RADIUS, top + RADIUS)
}

/// The ends of the axes, the far ones first.
fn ends(centre: Pos2, session: &EditorSession) -> Vec<End> {
    let view = session.camera.view_matrix();
    let axes = [
        (Vec3::X, "X", AXIS_X),
        (Vec3::Y, "Y", AXIS_Y),
        (Vec3::Z, "Z", AXIS_Z),
    ];
    let mut ends: Vec<End> = axes
        .into_iter()
        .flat_map(|(axis, letter, colour)| {
            [1.0, -1.0].map(|sign| {
                let seen = view.transform_vector3(axis * sign);
                End {
                    axis: axis * sign,
                    letter,
                    colour,
                    at: centre + egui::vec2(seen.x, -seen.y) * ARM,
                    depth: seen.z,
                }
            })
        })
        .collect();
    ends.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    ends
}

/// Draws the gizmo of the pane `rect` and carries out a click or a drag on it.
pub(super) fn show(ui: &mut Ui, rect: Rect, session: &mut EditorSession) -> Option<Rect> {
    let centre = centre(rect);
    let area = Rect::from_center_size(centre, egui::Vec2::splat(2.0 * RADIUS));
    if !rect.contains_rect(area) {
        return None;
    }
    let id = egui::Id::unique("viewport_axis_gizmo");
    let response = ui.interact(area, id, Sense::drag());
    if response.dragged_by(egui::PointerButton::Primary) {
        let delta = response.drag_delta();
        session.camera.orbit(delta.x, -delta.y, ORBIT_SENSITIVITY);
    }
    let painter = ui.painter_at(area.expand(1.0));
    let hovered = response.hovered() || response.dragged();
    let backdrop = if hovered {
        SCRIM
    } else {
        SCRIM.gamma_multiply(0.5)
    };
    painter.circle_filled(centre, RADIUS, backdrop);
    for end in ends(centre, session) {
        end_button(ui, &painter, &end, (centre, id), session);
    }
    // Last, so that it is over the ends of an axis that points at the camera.
    centre_button(ui, centre, id, session);
    Some(area)
}

/// The centre: a click switches between perspective and orthographic projection.
fn centre_button(ui: &mut Ui, centre: Pos2, id: egui::Id, session: &mut EditorSession) {
    let area = Rect::from_center_size(centre, egui::Vec2::splat(2.0 * CENTRE));
    let response = ui.interact(area, id.with("centre"), Sense::click());
    let name = "Switch perspective and orthographic";
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
    if response.hovered() {
        ui.painter()
            .circle_stroke(centre, CENTRE, (1.5, TEXT_PRIMARY));
    }
    let to = if session.camera.orthographic {
        "Perspective"
    } else {
        "Orthographic"
    };
    if response.on_hover_text(to).clicked() {
        session.camera.orthographic = !session.camera.orthographic;
    }
}

/// One end: drawn, and a click looks along its axis.
fn end_button(
    ui: &mut Ui,
    painter: &egui::Painter,
    end: &End,
    (centre, id): (Pos2, egui::Id),
    session: &mut EditorSession,
) {
    let view = AxisView::from_side(end.axis);
    let area = Rect::from_center_size(end.at, egui::Vec2::splat(2.0 * end.radius() + 2.0));
    let response = ui.interact(area, id.with(view.name()), Sense::click());
    let name = format!("{} view", view.name());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, true, &name));
    let colour = if response.hovered() {
        end.colour.lerp_to_gamma(Color32::WHITE, HOVER_LIGHTEN)
    } else {
        end.colour
    };
    if end.positive() {
        painter.line_segment([centre, end.at], (2.0, colour));
        painter.circle_filled(end.at, POSITIVE, colour);
        let font = egui::FontId::new(10.5, semibold());
        painter.text(
            end.at,
            egui::Align2::CENTER_CENTER,
            end.letter,
            font,
            TEXT_ON_KIND,
        );
    } else {
        let fill = if response.hovered() {
            colour
        } else {
            colour.gamma_multiply(0.35)
        };
        painter.circle_filled(end.at, NEGATIVE, fill);
        painter.circle_stroke(end.at, NEGATIVE, (1.5, colour));
    }
    if response.on_hover_text(view.name()).clicked() {
        session.camera.look_along(view);
    }
}
