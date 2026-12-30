//! The reflection probes (ADR-0095) and the volumes of light probes of the world.

use vibe_core::ecs::{Active, Entity, World};
use vibe_renderer::{
    DepthOfWater, ProbePlace, ProbeVolume, ReflectionProbe, VolumePlace, WaterBody, WaterDepth,
    WaterWind,
};

use super::super::asset_paths;
use super::{with_names, world_transform, PictureOfSprites, RenderableEntity};
use crate::asset_loading::Named;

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
fn water(world: &mut World) -> Option<WaterBody> {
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
    let place = world_transform(world, entity);
    let depth = world.get::<WaterDepth>(entity);
    Some(WaterBody {
        entity,
        water: settings,
        time: world_time(world),
        depth: depth.map(|depth| DepthOfWater::of(depth, &place)),
        wind: world.get::<WaterWind>(entity).copied(),
    })
}

/// What an entity has to do with the level water of the scene.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum InWater {
    #[default]
    No,
    /// Level parts of it are the water.
    Sheet,
    /// The same, and the bed is seen through them (REQ-RND-163).
    OverBed,
}

/// The level water of the world, with the picture of its depth if it names one. Its entity is
/// marked among `entities`, and its picture added to `named` (REQ-RND-163).
pub(super) fn level_water(
    world: &mut World,
    entities: &mut [RenderableEntity],
    named: &mut Vec<Named>,
) -> (Option<WaterBody>, Option<PictureOfSprites>) {
    let water = water(world);
    let Some((entity, has_bed)) = water.as_ref().map(|w| (w.entity, w.depth.is_some())) else {
        return (water, None);
    };
    for drawn in entities.iter_mut().filter(|drawn| drawn.entity == entity) {
        drawn.water = if has_bed {
            InWater::OverBed
        } else {
            InWater::Sheet
        };
    }
    let map = world.get::<WaterDepth>(entity);
    let map = map.and_then(|depth| depth.map.clone());
    let root = asset_paths::root_of(world);
    let map = map.map(|name| {
        with_names(world, |_, names| PictureOfSprites {
            id: asset_paths::texture_id(names, &name),
            file: root.file_of(&name),
        })
    });
    named.extend(map.iter().map(|map| Named::Image(map.id)));
    (water, map)
}

/// The time of the world in the picture of this frame, in seconds (REQ-CORE-035, criterion
/// 5), if the world has its clock and its fixed step. It is not the time of the program: it
/// is the same again when the world is set to the same time, and when a game stops the
/// clock it goes on to the time of that clock, within one step, and stands there.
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

    // REQ-RND-093, criterion 1, with REQ-CORE-035, criterion 5.
    #[test]
    fn req_rnd_093_the_time_of_water_is_that_of_the_picture_between_two_steps() {
        use std::time::Duration;
        use vibe_core::{App, Clock, FixedTime, WorldClock};
        let mut app = App::new();
        let step = Duration::from_millis(10);
        app.world_mut().resource_mut::<FixedTime>().set_step(step);
        let frame = |app: &mut App, millis: u64| {
            let length = Duration::from_millis(millis);
            app.world_mut().resource_mut::<Clock>().set_frame(length);
            app.update();
            world_time(app.world()).expect("a world with its clock")
        };
        let close = |time: f32, wanted: f32| (time - wanted).abs() < 1e-6;
        // Two steps and half of a third: the clock is at 20 ms, the picture at 15 ms.
        assert!(close(frame(&mut app, 25), 0.015));
        // A clock that is stopped keeps its 20 ms. The picture goes on to that time, which
        // it reaches with the next step, and stands there.
        app.world_mut().resource_mut::<WorldClock>().pause();
        assert!(close(frame(&mut app, 3), 0.018));
        assert!(close(frame(&mut app, 3), 0.020));
        assert!(close(frame(&mut app, 34), 0.020));
        // Without the clock, or without the step, there is no time of the world.
        let clock = app.world_mut().remove_resource::<WorldClock>();
        assert_eq!(world_time(app.world()), None);
        app.world_mut().insert_resource(clock.expect("the clock"));
        app.world_mut().remove_resource::<FixedTime>();
        assert_eq!(world_time(app.world()), None);
        assert_eq!(world_time(&World::new()), None);
    }
}
