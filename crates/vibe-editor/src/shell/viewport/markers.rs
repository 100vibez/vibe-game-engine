//! The markers of entities that the engine draws nothing for, drawn over the picture with the
//! egui painter: the icon of the entity's kind on a disc of the kind's colour
//! (REQ-EDITOR-147).
//!
//! A marker has the same size on the screen at any distance. It is not part of the scene.

use egui::Color32;

use crate::session::{EditorSession, Look, MarkerKind, Visible};
use crate::shell::icons;
use crate::shell::theme::icon_font;
use crate::shell::theme::tokens::{
    BG_BASE, KIND_CAMERA, KIND_CHARACTER, KIND_LIGHT, KIND_OTHER, KIND_SKY, KIND_SOUND,
    TEXT_ON_KIND,
};

use super::{View, SELECTION_COLOUR};

/// The radius of the disc, in points.
const RADIUS: f32 = 11.0;
/// The size of the icon on the disc, in points.
const ICON_SIZE: f32 = 14.0;
/// The width of the dark ring around the disc, which keeps it apart from a bright picture.
const OUTLINE: f32 = 1.5;
/// The width of the ring of a selected marker.
const SELECTION_RING: f32 = 2.0;
/// How far from its centre a marker is under the pointer: the disc and its rings.
const HIT_RADIUS: f32 = RADIUS + OUTLINE + SELECTION_RING;

/// Draws the markers of the active scene, the far ones first.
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
        paint_marker(painter, centre, kind, selected);
    }
}

/// Whether the marker of `entity` is under a point of the pane.
pub(super) fn is_under(point: egui::Pos2, view: &View, entity: &Visible) -> bool {
    let centre = view.project(entity.place.w_axis.truncate());
    centre.is_some_and(|centre| centre.distance(point) <= HIT_RADIUS)
}

/// The icon and the colour of a kind.
fn look_of(kind: MarkerKind) -> (char, Color32) {
    match kind {
        MarkerKind::Sun => (icons::DIRECTIONAL_LIGHT, KIND_LIGHT),
        MarkerKind::Lamp => (icons::POINT_LIGHT, KIND_LIGHT),
        MarkerKind::Spot => (icons::SPOT_LIGHT, KIND_LIGHT),
        MarkerKind::Ambient => (icons::LIT, KIND_LIGHT),
        MarkerKind::Camera => (icons::CAMERA, KIND_CAMERA),
        MarkerKind::Sky => (icons::SKY, KIND_SKY),
        MarkerKind::Sound => (icons::AUDIO_SOURCE, KIND_SOUND),
        MarkerKind::Character => (icons::CHARACTER, KIND_CHARACTER),
        MarkerKind::Door => (icons::DOOR, KIND_OTHER),
        MarkerKind::Collider => (icons::COLLIDER, KIND_OTHER),
        MarkerKind::Other => (icons::EMPTY, KIND_OTHER),
    }
}

fn paint_marker(painter: &egui::Painter, centre: egui::Pos2, kind: MarkerKind, selected: bool) {
    let (icon, colour) = look_of(kind);
    if selected {
        let ring = RADIUS + OUTLINE + SELECTION_RING / 2.0;
        painter.circle_stroke(centre, ring, (SELECTION_RING, SELECTION_COLOUR));
    }
    painter.circle_filled(centre, RADIUS + OUTLINE, BG_BASE);
    painter.circle_filled(centre, RADIUS, colour);
    painter.text(
        centre,
        egui::Align2::CENTER_CENTER,
        icon,
        icon_font(ICON_SIZE, true),
        TEXT_ON_KIND,
    );
}
