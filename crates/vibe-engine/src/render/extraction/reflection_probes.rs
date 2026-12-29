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

/// One water level per view. Entity order keeps the choice stable across ECS table moves.
pub(super) fn water(world: &mut World) -> Option<vibe_renderer::WaterBody> {
    let mut query = world.query_filtered::<(Entity, &vibe_renderer::LevelWater), Active>();
    let mut waters = query.iter(world);
    let (mut entity, mut settings) = waters.next().map(|(e, w)| (e, *w))?;
    let mut multiple = false;
    for (next, water) in waters {
        multiple = true;
        if next < entity {
            (entity, settings) = (next, *water);
        }
    }
    if multiple && !world.contains_resource::<WaterWarning>() {
        log::warn!("Multiple active LevelWater components; only the first entity ({entity:?}) is reflected.");
        world.insert_resource(WaterWarning);
    }
    Some(vibe_renderer::WaterBody {
        entity,
        water: settings,
        time: world_time(world),
    })
}

/// The time of the world in the picture of this frame, in seconds, if the world has a clock
/// (REQ-CORE-035). It is not the time of the program: what follows it stands while a game
/// has stopped its world, and is the same again when the world is set to the same time.
fn world_time(world: &World) -> Option<f32> {
    let clock = world.get_resource::<vibe_core::WorldClock>()?;
    let fixed = world.get_resource::<vibe_core::FixedTime>()?;
    Some(clock.drawn(fixed).as_secs_f32())
}

struct WaterWarning;
vibe_core::resource!(WaterWarning);

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_renderer::LevelWater;

    #[test]
    fn req_rnd_093_multiple_levels_choose_one_and_remember_the_warning() {
        let mut world = World::new();
        let a = world.spawn((LevelWater::default(),));
        assert_eq!(water(&mut world).expect("one level").entity, a);
        assert!(!world.contains_resource::<WaterWarning>());
        let b = world.spawn((LevelWater::default(),));
        assert_eq!(water(&mut world).expect("two levels").entity, a.min(b));
        assert!(world.contains_resource::<WaterWarning>());
        world.despawn(a);
        assert_eq!(water(&mut world).expect("remaining level").entity, b);
        assert!(world.contains_resource::<WaterWarning>());
    }
}
