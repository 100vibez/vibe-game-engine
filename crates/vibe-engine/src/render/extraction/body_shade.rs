//! The boxes by which bodies take the light of the sky (REQ-RND-171).

use glam::Vec3;
use vibe_core::ecs::{Active, Entity, World};
use vibe_renderer::{choose_bodies, BodyShade, BodyUniform};

use super::world_transform;

/// The boxes of the bodies of the world that count in a picture from `eye`, in their places.
pub(super) fn collect_bodies(world: &mut World, eye: Vec3) -> Vec<BodyUniform> {
    let mut query = world.query_filtered::<(Entity, &BodyShade), Active>();
    let bodies: Vec<(Entity, BodyShade)> = query
        .iter(world)
        .map(|(entity, body)| (entity, *body))
        .collect();
    let placed = bodies
        .iter()
        .filter_map(|(entity, body)| BodyUniform::of(body, &world_transform(world, *entity)))
        .collect();
    choose_bodies(placed, eye)
}
