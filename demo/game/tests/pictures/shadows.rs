//! Run the renderer's allocator on the live inputs of the frame and read its
//! first-layer numbers. Check them against the documented nearest-first rule.

use vibe_engine::core::GlobalTransform;
use vibe_engine::ecs::{Active, Entity, World};
use vibe_engine::math::Vec3;
use vibe_engine::renderer::local_shadows::{assign_local_shadows, MAX_LOCAL_SHADOW_LAYERS};
use vibe_engine::renderer::{LampUniform, PointLight, SpotLight};

/// Both camera fixtures use perspective. The renderer packs points, then spots,
/// in entity order within each kind (REQ-CORE-028).
pub fn owners(world: &mut World, eye: Vec3) -> Vec<Entity> {
    let mut points = world.query_filtered::<(Entity, &GlobalTransform, &PointLight), Active>();
    let mut points: Vec<_> = points
        .iter(world)
        .map(|(id, place, light)| (id, (place.matrix().w_axis.truncate(), light.clone())))
        .collect();
    let mut spots = world.query_filtered::<(Entity, &GlobalTransform, &SpotLight), Active>();
    let mut spots: Vec<_> = spots
        .iter(world)
        .map(|(id, place, light)| {
            let (_, rotation, position) = place.matrix().to_scale_rotation_translation();
            let mut light = light.clone();
            light.direction = rotation * light.direction;
            (id, (position, light))
        })
        .collect();
    points.sort_unstable_by_key(|row| row.0);
    spots.sort_unstable_by_key(|row| row.0);

    let point = points
        .iter()
        .map(|(id, (at, light))| (*id, *at, light.cast_shadows, 6));
    let spot = spots
        .iter()
        .map(|(id, (at, light))| (*id, *at, light.cast_shadows, 1));
    let entries: Vec<_> = point.chain(spot).collect();
    let points: Vec<_> = points.into_iter().map(|row| row.1).collect();
    let spots: Vec<_> = spots.into_iter().map(|row| row.1).collect();
    let point = points
        .iter()
        .map(|(at, light)| LampUniform::from_point(light, *at));
    let spot = spots
        .iter()
        .map(|(at, light)| LampUniform::from_spot(light, *at));
    let mut lamps: Vec<_> = point.chain(spot).collect();
    let maps = assign_local_shadows(&mut lamps, &points, &spots, eye, None);
    check(&entries, &lamps, maps.len(), eye)
}

fn check(
    entries: &[(Entity, Vec3, bool, usize)],
    lamps: &[LampUniform],
    maps: usize,
    eye: Vec3,
) -> Vec<Entity> {
    let mut nearest: Vec<_> = entries.iter().enumerate().collect();
    nearest.sort_by(|(_, a), (_, b)| {
        eye.distance_squared(a.1)
            .total_cmp(&eye.distance_squared(b.1))
    });
    let mut used = 0;
    let mut owners = Vec::new();
    for (index, &(entity, _, casts, cost)) in nearest {
        let layer = lamps[index].color[3] as usize;
        if casts && used + cost <= MAX_LOCAL_SHADOW_LAYERS {
            assert_eq!(layer, used + 1, "wrong first layer for {entity:?}");
            used += cost;
            owners.push(entity);
        } else {
            assert_eq!(layer, 0, "unexpected shadow for {entity:?}");
        }
    }
    assert_eq!(maps, used);
    owners
}
