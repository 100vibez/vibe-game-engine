//! Move the drawn ripples in a circle without moving a collision surface.
use vibe_engine::prelude::{Entity, Transform, Vec3, World};

const RADIUS: f64 = 2.0;
const SPEED: f64 = 0.15;

pub(super) struct Drift {
    surface: Entity,
    centre: Vec3,
    angle: f64,
}

impl Drift {
    pub(super) fn new(world: &World, surface: Entity) -> Self {
        let centre = world
            .get::<Transform>(surface)
            .expect("water surface")
            .position;
        Self {
            surface,
            centre,
            angle: 0.0,
        }
    }

    pub(super) fn advance(&mut self, world: &mut World, dt: f32) {
        self.angle = (self.angle + f64::from(dt) * SPEED / RADIUS) % std::f64::consts::TAU;
        let (sin, cos) = self.angle.sin_cos();
        let displacement = Vec3::new(cos as f32, 0.0, sin as f32) * RADIUS as f32;
        world
            .get_mut::<Transform>(self.surface)
            .expect("water surface")
            .position = self.centre + displacement;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_drift_keeps_its_radius_and_speed_across_the_end_of_a_turn() {
        let mut world = World::new();
        let centre = Vec3::new(32.0, -18.0, -9.0);
        let surface = world.spawn((Transform::from_position(centre),));
        let mut drift = Drift::new(&world, surface);
        let mut previous = centre + Vec3::X * 2.0;
        for _ in 0..5100 {
            drift.advance(&mut world, 1.0 / 60.0);
            let at = world.get::<Transform>(surface).expect("water").position;
            assert_eq!(at.y, centre.y);
            assert!((at.distance(centre) - 2.0).abs() < 0.00001);
            assert!((at.distance(previous) - 0.15 / 60.0).abs() < 0.00001);
            previous = at;
        }
    }
}
