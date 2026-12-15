//! The reflection probes of the world (ADR-0095).

use vibe_core::ecs::{Entity, World};
use vibe_renderer::{ProbePlace, ReflectionProbe};

use super::world_transform;

/// Every reflection probe of the world, in its place.
pub(super) fn collect_reflection_probes(world: &mut World) -> Vec<ProbePlace> {
    let mut query = world.query::<(Entity, &ReflectionProbe)>();
    let probes: Vec<(Entity, ReflectionProbe)> = query
        .iter(world)
        .map(|(entity, probe)| (entity, probe.clone()))
        .collect();
    probes
        .iter()
        .map(|(entity, probe)| ProbePlace::of(probe, &world_transform(world, *entity)))
        .collect()
}
