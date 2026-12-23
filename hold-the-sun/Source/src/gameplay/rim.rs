//! Three holes in the closed lid throw long rays as the near rock clears the wheel.
use super::stars::Hit;
use vibe_engine::advanced::PhysicsWorld;
use vibe_engine::physics::QueryFilter;
use vibe_engine::prelude::*;

pub(super) struct Rim {
    origin: Vec3,
    rays: Vec<(Vec3, Entity)>,
    receivers: Vec<Entity>,
}

impl Rim {
    pub(super) fn new(world: &mut World, scene: &super::Scene) -> Self {
        let origin = scene.overlook + Vec3::new(-1.6, 1.49, 0.2);
        let mut rays = Vec::new();
        for name in ["First rim hole", "Second rim hole", "Third rim hole"] {
            let Some(p) = scene
                .names
                .get(name)
                .and_then(|e| world.get::<Transform>(*e))
            else {
                continue;
            };
            let direction = (p.position - origin).normalize();
            let sprite = super::footfalls::pictures::sprite(55).with_color([3.6, 1.5, 0.42, 1.0]);
            let dot = world.spawn((
                Name::new(format!("{name} spot")),
                Transform::default(),
                GlobalTransform::default(),
                sprite,
            ));
            rays.push((direction, dot));
        }
        let receivers = scene
            .names
            .iter()
            .filter(|(n, _)| n.starts_with("Orbit block ") || n.as_str() == "Wheel edge")
            .map(|(_, e)| *e)
            .collect();
        Self {
            origin,
            rays,
            receivers,
        }
    }

    pub(super) fn draw(&self, world: &mut World, at: Vec3, closed: bool, player: Entity) {
        let near = closed && at.distance_squared(self.origin) < 10.0;
        let filter = QueryFilter::new().excluding(player);
        for &(dir, dot) in &self.rays {
            let hit = near
                .then(|| {
                    world
                        .get_resource::<PhysicsWorld>()?
                        .ray_cast_filtered(at, dir, 65.0, true, &filter)
                })
                .flatten()
                .filter(|h| self.receivers.contains(&h.entity));
            world.get_mut::<Sprite>(dot).expect("rim spot").visible = hit.is_some();
            if let Some(h) = hit {
                let pose = Hit {
                    t: h.distance,
                    normal: h.normal,
                }
                .spot(at, dir, 0.006);
                *world.get_mut::<Transform>(dot).expect("rim spot pose") = pose;
            }
        }
    }
}
