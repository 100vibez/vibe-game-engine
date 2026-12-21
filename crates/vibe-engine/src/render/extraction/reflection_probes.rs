//! The reflection probes (ADR-0095) and the volumes of light probes of the world.

use vibe_core::ecs::{Active, Entity, World};
use vibe_renderer::{ProbePlace, ProbeVolume, ReflectionProbe, VolumePlace};

use super::world_transform;

/// Every reflection probe of the world, in its place.
pub(super) fn collect_reflection_probes(world: &mut World) -> Vec<ProbePlace> {
    let mut query = world.query_filtered::<(Entity, &ReflectionProbe), Active>();
    let probes: Vec<(Entity, ReflectionProbe)> = query
        .iter(world)
        .map(|(entity, probe)| (entity, probe.clone()))
        .collect();
    probes
        .iter()
        .map(|(entity, probe)| ProbePlace::of(probe, &world_transform(world, *entity)))
        .collect()
}

/// Every volume of light probes of the world, in its place (ADR-0119).
pub(super) fn collect_probe_volumes(world: &mut World) -> Vec<VolumePlace> {
    let mut query = world.query_filtered::<(Entity, &ProbeVolume), Active>();
    let volumes: Vec<(Entity, ProbeVolume)> = query
        .iter(world)
        .map(|(entity, volume)| (entity, volume.clone()))
        .collect();
    volumes
        .iter()
        .map(|(entity, volume)| VolumePlace::of(volume, &world_transform(world, *entity)))
        .collect()
}
