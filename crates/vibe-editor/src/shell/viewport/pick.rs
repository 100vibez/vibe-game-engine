//! What is under the pointer: the entity a click selects, and the point of the ground a
//! dropped model goes to.

use glam::{Mat4, Vec3};
use uuid::Uuid;
use vibe_scene::SceneDocument;

use crate::picking::{ray_aabb_intersection, Aabb, Ray};
use crate::world_transform::world_matrices;

/// The farthest along the ray a dropped model is placed on the ground.
const MAX_GROUND_DISTANCE: f32 = 100.0;
/// How far from the camera a dropped model is placed when the ray misses the ground.
const DROP_DISTANCE: f32 = 5.0;

/// The nearest enabled entity hit by `ray`, if any.
///
/// Each entity is the cube it is drawn as: one unit wide, at its world transform, which
/// combines its own with those of its ancestors (REQ-EDITOR-069). Disabled entities are not
/// drawn and cannot be hit.
pub(super) fn entity_at(ray: &Ray, document: &SceneDocument) -> Option<Uuid> {
    let world = world_matrices(document);
    document
        .entities
        .iter()
        .filter(|entity| entity.enabled)
        .filter_map(|entity| {
            let model = world.get(&entity.id)?;
            hit_distance(ray, *model).map(|distance| (distance, entity.id))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, id)| id)
}

/// How far along `ray` it first meets the cube placed by the world matrix `model`.
fn hit_distance(ray: &Ray, model: Mat4) -> Option<f32> {
    if model.determinant().abs() <= f32::EPSILON {
        return None;
    }
    let to_local = model.inverse();
    // Not normalised, so that a distance along it is the same as along `ray`.
    let local = Ray {
        origin: to_local.transform_point3(ray.origin),
        direction: to_local.transform_vector3(ray.direction),
    };
    ray_aabb_intersection(&local, &Aabb::unit_cube()).filter(|&distance| distance >= 0.0)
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
