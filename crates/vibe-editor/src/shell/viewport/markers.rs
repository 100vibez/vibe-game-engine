//! The markers of entities that the engine draws nothing for, drawn over the picture with the
//! egui painter: a lamp, a camera, or a diamond for any other entity.
//!
//! A marker has the same size on the screen at any distance. It is not part of the scene.

use crate::session::{EditorSession, Look, MarkerKind, Visible};

use super::{View, SELECTION_COLOUR};

/// The radius of a marker, in points.
const RADIUS: f32 = 9.0;
/// The width of the lines of a marker, in points.
const LINE_WIDTH: f32 = 1.5;
/// The number of rays of the marker of a light.
const RAYS: usize = 8;
const LINE_COLOUR: egui::Color32 = crate::shell::theme::tokens::TEXT_PRIMARY;
/// Behind a marker, so that it can be seen on any picture.
const BACKGROUND: egui::Color32 = crate::shell::theme::tokens::SCRIM;

/// Draws the markers of the active scene, the far ones first and the selected ones in the
/// colour of the selection.
pub(super) fn paint(painter: &egui::Painter, view: &View, session: &EditorSession) {
    let selection = session.selection();
    let mut markers: Vec<_> = session
        .visible_entities()
        .iter()
        .filter_map(|entity| {
            let Look::Marker(kind) = entity.look else {
                return None;
            };
            let centre = view.project(entity.place.w_axis.truncate())?;
            let distance = (entity.place.w_axis.truncate() - view.camera_position).length();
            Some((distance, centre, kind, selection.contains(&entity.id)))
        })
        .collect();
    markers.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, centre, kind, selected) in markers {
        let colour = if selected {
            SELECTION_COLOUR
        } else {
            LINE_COLOUR
        };
        paint_marker(painter, centre, kind, colour);
    }
}

/// Whether the marker of `entity` is under a point of the pane.
pub(super) fn is_under(point: egui::Pos2, view: &View, entity: &Visible) -> bool {
    let centre = view.project(entity.place.w_axis.truncate());
    centre.is_some_and(|centre| centre.distance(point) <= RADIUS)
}

fn paint_marker(
    painter: &egui::Painter,
    centre: egui::Pos2,
    kind: MarkerKind,
    colour: egui::Color32,
) {
    let stroke = egui::Stroke::new(LINE_WIDTH, colour);
    painter.circle_filled(centre, RADIUS, BACKGROUND);
    match kind {
        MarkerKind::Light => {
            painter.circle_filled(centre, RADIUS * 0.35, colour);
            for ray in 0..RAYS {
                let angle = ray as f32 / RAYS as f32 * std::f32::consts::TAU;
                let direction = egui::Vec2::angled(angle) * RADIUS;
                painter.line_segment(
                    [centre + direction * 0.55, centre + direction * 0.85],
                    stroke,
                );
            }
        }
        MarkerKind::Camera => {
            let at = |x: f32, y: f32| centre + egui::vec2(x, y) * RADIUS;
            let body = egui::Rect::from_min_max(at(-0.65, -0.35), at(0.2, 0.35));
            painter.rect_filled(body, 1.0, colour);
            let lens = vec![at(0.25, 0.0), at(0.7, -0.35), at(0.7, 0.35)];
            painter.add(egui::Shape::convex_polygon(
                lens,
                colour,
                egui::Stroke::NONE,
            ));
        }
        MarkerKind::Other => {
            let corners = [(0.0, -0.6), (0.6, 0.0), (0.0, 0.6), (-0.6, 0.0)];
            let corners = corners.map(|(x, y)| centre + egui::vec2(x, y) * RADIUS);
            painter.add(egui::Shape::closed_line(corners.to_vec(), stroke));
        }
    }
}
