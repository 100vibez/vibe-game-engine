//! The looks of surfaces of the scene (ADR-0218).

use vibe_core::ecs::{Active, Entity, World};
use vibe_renderer::SurfaceLooks;

/// The looks of the scene, if it has any. Of several active lists the one of the first entity
/// counts: entity order keeps the choice stable across ECS table moves.
pub(super) fn looks(world: &mut World) -> Option<SurfaceLooks> {
    let mut query = world.query_filtered::<(Entity, &SurfaceLooks), Active>();
    query
        .iter(world)
        .filter(|(_, looks)| !looks.looks.is_empty())
        .min_by_key(|(entity, _)| *entity)
        .map(|(_, looks)| looks.clone())
}
