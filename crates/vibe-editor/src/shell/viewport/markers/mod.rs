//! The markers of the entities that the picture does not show, drawn over it with the egui
//! painter: the icon of the entity's kind on a disc of the kind's colour (REQ-EDITOR-147), the
//! kind and its icon being those of the Hierarchy (REQ-EDITOR-110).
//!
//! Only an entity that draws nothing and holds nothing that draws has one ([`rule`],
//! REQ-EDITOR-149). A marker is smaller and fainter far away, and dimmed where the scene hides
//! it ([`look`], REQ-EDITOR-157). The Gizmos menu hides groups of them and sets the size of
//! their icons (REQ-EDITOR-158). A marker is not part of the scene.

mod link;
mod look;
mod rule;

pub use link::{DrawnMarker, MarkerLink};

use uuid::Uuid;

use crate::session::{EditorSession, Look, Visible};
use crate::shell::hierarchy::Kind;
use crate::shell::theme::icon_font;
use crate::shell::theme::tokens::{BG_BASE, TEXT_ON_KIND};

use super::{View, SELECTION_COLOUR};

/// The size of the icon on the disc at full size, in points.
const ICON_SIZE: f32 = 14.0;
/// The width of the dark ring around the disc, which keeps it apart from a bright picture.
const OUTLINE: f32 = 1.5;
/// The width of the ring of a selected marker.
const SELECTION_RING: f32 = 2.0;

/// A marker of this frame.
struct Marker {
    drawn: DrawnMarker,
    kind: Kind,
    selected: bool,
    /// How far it is: the far ones are drawn first.
    distance: f32,
    opacity: f32,
}

/// Draws the markers of the active scene, the far ones first, and lists them in `link`.
/// `gizmo` is the centre of the gizmo, when one is shown: a marker on it is fainter.
pub(super) fn paint(
    painter: &egui::Painter,
    view: &View,
    session: &EditorSession,
    link: &mut MarkerLink,
    gizmo: Option<egui::Pos2>,
) {
    let mut markers = markers(view, session, link);
    markers.sort_by(|a, b| b.distance.total_cmp(&a.distance));
    link.drawn = markers.iter().map(|marker| marker.drawn).collect();
    for mut marker in markers {
        let on_gizmo = gizmo.is_some_and(|centre| {
            centre.distance(marker.drawn.centre) <= marker.drawn.radius + OUTLINE
        });
        if on_gizmo {
            marker.opacity *= look::UNDER_GIZMO_OPACITY;
        }
        paint_marker(painter, &marker);
    }
}

/// The entities whose marker is under a point of the pane.
pub(super) fn under(
    point: egui::Pos2,
    view: &View,
    session: &EditorSession,
    link: &MarkerLink,
) -> Vec<Uuid> {
    let markers = markers(view, session, link);
    let hit = |marker: &&Marker| {
        let reach = marker.drawn.radius + OUTLINE + SELECTION_RING;
        marker.drawn.centre.distance(point) <= reach
    };
    markers
        .iter()
        .filter(hit)
        .map(|marker| marker.drawn.entity)
        .collect()
}

/// The markers of the entities that the viewport shows, whose group the Gizmos menu shows,
/// that are in the pane, in front of the camera, and not faded out.
fn markers(view: &View, session: &EditorSession, link: &MarkerLink) -> Vec<Marker> {
    let Some(document) = session.active_document() else {
        return Vec::new();
    };
    let shown = &session.preferences.markers;
    let types = session.component_types();
    let lineages = session.lineages();
    let selection = session.selection();
    let visible = session.visible_entities();
    let marker = |entity: &Visible| {
        let Look::Marker = entity.look else {
            return None;
        };
        let data = document.get_entity(entity.id)?;
        let kind = Kind::of(data, types);
        let lineage = lineages.get(&entity.id).copied().unwrap_or_default();
        if !rule::has_marker(data, kind, lineage) || !shown.shows(rule::group_of(data, kind)) {
            return None;
        }
        let position = entity.place.w_axis.truncate();
        let centre = view.project(position)?;
        let orthographic = view.orthographic_distance.is_some();
        let sized = look::at_distance(view.size_distance(position), orthographic);
        let opacity = look::behind(sized.opacity, link.hidden(entity.id));
        let drawn = DrawnMarker {
            entity: entity.id,
            position,
            centre,
            radius: look::RADIUS * sized.scale * shown.size.factor(),
        };
        let on_screen = view.rect.expand(drawn.radius).contains(centre);
        (on_screen && opacity >= look::INVISIBLE).then(|| Marker {
            drawn,
            kind,
            selected: selection.contains(&entity.id),
            distance: (position - view.camera_position).length(),
            opacity,
        })
    };
    visible.iter().filter_map(marker).collect()
}

fn paint_marker(painter: &egui::Painter, marker: &Marker) {
    let (centre, radius) = (marker.drawn.centre, marker.drawn.radius);
    let (icon, colour) = (marker.kind.icon(), marker.kind.colour());
    let faded = |colour: egui::Color32| colour.gamma_multiply(marker.opacity);
    // The icon follows the disc; the rings stay thick enough to be seen.
    let scale = radius / look::RADIUS;
    let rings = scale.max(0.75);
    let (outline, ring) = (OUTLINE * rings, SELECTION_RING * rings);
    if marker.selected {
        let selection = faded(SELECTION_COLOUR);
        painter.circle_stroke(centre, radius + outline + ring / 2.0, (ring, selection));
    }
    painter.circle_filled(centre, radius + outline, faded(BG_BASE));
    painter.circle_filled(centre, radius, faded(colour));
    painter.text(
        centre,
        egui::Align2::CENTER_CENTER,
        icon,
        icon_font(ICON_SIZE * scale, true),
        faded(TEXT_ON_KIND),
    );
}
