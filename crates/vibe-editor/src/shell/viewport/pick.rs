//! The entity a click selects.

use uuid::Uuid;

use crate::session::{EditorSession, Look, Visible};

use super::markers::{self, MarkerLink};
use super::View;

/// The nearest entity whose drawn mesh, sprite or marker is under `point`, if any.
///
/// The entities are those that the picture shows and that are not locked
/// ([`EditorSession::pickable_entities`]), each at its world transform, which combines its
/// own with those of its ancestors (REQ-EDITOR-069). What is not drawn cannot be hit.
///
/// A sprite is hit anywhere in its rectangle and counts at the depth of its entity, as the
/// engine orders sprites (REQ-EDITOR-148). Of two at the same depth, the later entity is
/// drawn in front, and is the one hit. A marker, at the size it has on the screen
/// (REQ-EDITOR-157), counts at the depth of its entity too.
pub(super) fn entity_at(
    point: egui::Pos2,
    view: &View,
    session: &mut EditorSession,
    markers: &MarkerLink,
) -> Option<Uuid> {
    let on_markers = markers::under(point, view, session, markers);
    let ray = view.ray(point);
    let entities = session.pickable_entities();
    let depth = |entity: &Visible| (entity.place.w_axis.truncate() - ray.origin).dot(ray.direction);
    let hits = entities.iter().rev().filter_map(|entity| {
        let distance = match entity.look {
            Look::Mesh(..) => session.hit_mesh(&ray, entity),
            Look::Sprite(_) => session
                .sprite_rect(entity)
                .filter(|rect| rect.is_hit(&ray))
                .map(|_| depth(entity)),
            Look::Marker => on_markers.contains(&entity.id).then(|| depth(entity)),
        };
        Some((distance?, entity.id))
    });
    // The first of equal distances is the later entity.
    hits.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id)
}
