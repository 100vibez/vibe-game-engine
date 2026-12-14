//! What is under the pointer: the entity a click selects, and the point of the ground a
//! dropped model goes to.

use glam::Vec3;
use uuid::Uuid;
use vibe_renderer::Ray;

use crate::session::{EditorSession, Look};

use super::{markers, View};

/// The farthest along the ray a dropped model is placed on the ground.
const MAX_GROUND_DISTANCE: f32 = 100.0;
/// How far from the camera a dropped model is placed when the ray misses the ground.
const DROP_DISTANCE: f32 = 5.0;

/// The nearest entity whose drawn mesh or whose marker is under `point`, if any.
///
/// The entities are those that the picture shows and that are not locked
/// ([`EditorSession::pickable_entities`]), each at its world transform, which combines its
/// own with those of its ancestors (REQ-EDITOR-069). What is not drawn cannot be hit.
pub(super) fn entity_at(
    point: egui::Pos2,
    view: &View,
    session: &mut EditorSession,
) -> Option<Uuid> {
    let ray = view.ray(point);
    let entities = session.pickable_entities();
    let hits = entities.iter().filter_map(|entity| {
        let distance = match entity.look {
            Look::Mesh(..) => session.hit_mesh(&ray, entity),
            Look::Marker(_) => markers::is_under(point, view, entity)
                .then(|| (entity.place.w_axis.truncate() - ray.origin).dot(ray.direction)),
        };
        Some((distance?, entity.id))
    });
    hits.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, id)| id)
}

/// Where `ray` meets the ground (the plane Y = 0) within reach, or else a point a few units in
/// front of the camera along it, as in the old interface.
pub(super) fn ground_point(ray: &Ray, camera_position: Vec3) -> Vec3 {
    if ray.direction.y.abs() > f32::EPSILON {
        let distance = -ray.origin.y / ray.direction.y;
        if distance > 0.0 && distance < MAX_GROUND_DISTANCE {
            return ray.point_at(distance);
        }
    }
    camera_position + ray.direction * DROP_DISTANCE
}
