//! Body motion, separate from the camera and from the physical shadow caster.
use super::{Play, Vec3, World};
use vibe_engine::advanced::PhysicsWorld;
use vibe_engine::physics::QueryFilter;
use vibe_engine::prelude::{ColliderShape, Quat};

pub(super) struct Motion {
    velocity: Vec3,
    floor: f32,
    body_height: f32,
    pub(super) phase: f32,
    step_time: f32,
    bob: bool,
}

impl Motion {
    pub(super) fn new(floor: f32, bob: bool) -> Self {
        Self {
            velocity: Vec3::ZERO,
            floor,
            body_height: floor,
            phase: 0.0,
            step_time: 1.0,
            bob,
        }
    }

    /// Small vertical corrections at a resting contact do not move the eye or hand.
    pub(super) fn body(&mut self, feet: Vec3) -> Vec3 {
        if (feet.y - self.body_height).abs() >= 0.0005 {
            self.body_height = feet.y;
        }
        feet.with_y(self.body_height)
    }

    pub(super) fn velocity(&mut self, input: Vec3, dt: f32) -> Vec3 {
        let duration = if input == Vec3::ZERO { 0.10 } else { 0.15 };
        let delta = input * 1.70 - self.velocity;
        self.velocity += delta.clamp_length_max(1.70 * dt / duration);
        self.velocity
    }

    pub(super) fn eye(&mut self, feet: Vec3, dt: f32, step: bool) -> Vec3 {
        self.floor += (feet.y - self.floor) * (1.0 - (-dt / 0.12).exp());
        self.phase = (self.phase + dt * std::f32::consts::TAU * 0.22) % std::f32::consts::TAU;
        self.step_time = if step { 0.0 } else { self.step_time + dt };
        let dip = if self.bob { self.dip() } else { 0.0 };
        feet.with_y(self.floor + 1.63 - dip)
    }

    pub(super) fn dip(&self) -> f32 {
        let phase = (self.step_time / 0.26).min(1.0);
        0.008 * (std::f32::consts::PI * phase).sin().powi(2)
    }

    pub(super) fn reset(&mut self, floor: f32) {
        *self = Self::new(floor, self.bob);
    }
}

pub(super) fn camera_bob(settings: &str) -> bool {
    settings
        .lines()
        .filter_map(|line| line.split_once('='))
        .find(|(key, _)| key.trim() == "camera_bob")
        .is_none_or(|(_, value)| !value.trim().eq_ignore_ascii_case("off"))
}

/// Keep the authored horizontal view when the window narrows. The physical grip stays put.
pub(super) fn frame_view(world: &mut World, camera: vibe_engine::prelude::Entity, vertical: f32) {
    use vibe_engine::{prelude::Camera, render::ScreenSize, renderer::Projection};
    let aspect = world
        .get_resource::<ScreenSize>()
        .filter(|s| s.width > 0 && s.height > 0)
        .map_or(16.0 / 9.0, |s| s.width as f32 / s.height as f32);
    let factor = ((16.0 / 9.0) / aspect).max(1.0);
    let desired = 2.0 * ((vertical * 0.5).tan() * factor).atan();
    let mut lens = world.get_mut::<Camera>(camera).expect("player lens");
    if let Projection::Perspective { fov, .. } = &mut lens.projection {
        *fov = desired;
    }
}

impl Play {
    /// Sweep the bowl's housing toward the grip before drawing or projecting its light.
    pub(super) fn wall_offset(&self, world: &World, feet: Vec3) -> Vec3 {
        if self.bowl.resting() || self.bowl.in_transfer() {
            return Vec3::ZERO;
        }
        let Some(physics) = world.get_resource::<PhysicsWorld>() else {
            return Vec3::ZERO;
        };
        let to = self.bowl.position() + self.great_bowl.hand_offset();
        let start = feet.with_y(to.y);
        let reach = to - start;
        let filter = QueryFilter::new().excluding(self.player).without_sensors();
        let shape = ColliderShape::Cylinder {
            half_height: 0.145,
            radius: 0.17,
        };
        let cast = |origin: Vec3, direction: Vec3| {
            physics.shape_cast(
                &shape,
                origin + Vec3::Y * 0.025,
                Quat::IDENTITY,
                direction,
                direction.length(),
                &filter,
            )
        };
        let Some(hit) = cast(start, reach) else {
            return Vec3::ZERO;
        };
        let contact = clear_reach(start, reach, Some(hit.distance));
        let normal = hit.normal.with_y(0.0).normalize_or_zero();
        let remaining = to - contact;
        let slide = remaining - normal * remaining.dot(normal);
        if normal == Vec3::ZERO || slide.length_squared() < 1e-8 {
            return contact - to;
        }
        let limit = cast(contact, slide).map(|h| h.distance);
        clear_reach(contact, slide, limit) - to
    }
}

fn clear_reach(start: Vec3, reach: Vec3, distance: Option<f32>) -> Vec3 {
    distance.map_or(start + reach, |limit| {
        start + reach.normalize_or_zero() * (limit - 0.005).max(0.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn body_height_holds_submillimetre_corrections_until_the_feet_leave_the_band() {
        let mut motion = Motion::new(0.0, false);
        for y in [-0.000_146, 0.0001, 0.00031, 0.00049] {
            assert_eq!(
                motion.body(Vec3::new(2.0, y, 3.0)),
                Vec3::new(2.0, 0.0, 3.0)
            );
        }
        assert_eq!(motion.body(Vec3::Y * 0.00051).y, 0.00051);
        assert_eq!(motion.body(Vec3::Y * 0.00020).y, 0.00051);
    }
    #[test]
    fn walking_ramps_to_cruise_and_stops_in_six_ticks() {
        let mut m = Motion::new(0.0, true);
        for i in 1..=9 {
            assert!((m.velocity(Vec3::X, 1.0 / 60.0).x - i as f32 * 1.7 / 9.0).abs() < 0.0001);
        }
        for _ in 0..6 {
            m.velocity(Vec3::ZERO, 1.0 / 60.0);
        }
        assert!(m.velocity.length() < 0.0001);
    }
    #[test]
    fn a_grip_is_pulled_clear_of_a_wall_in_its_path() {
        let start = Vec3::new(0.0, 1.5, 0.0);
        let reach = Vec3::new(0.2, 0.0, -0.42);
        let shortened = clear_reach(start, reach, Some(0.19));
        assert!(shortened.distance(start) < 0.19);
        assert!(shortened.distance(start) > 0.18);
        assert_eq!(clear_reach(start, reach, None), start + reach);
    }
    #[test]
    fn camera_smooths_a_tread_and_only_bobs_when_enabled() {
        let mut enabled = Motion::new(0.17, camera_bob(""));
        let mut off = Motion::new(0.17, camera_bob("camera_bob = off"));
        assert!(enabled.eye(Vec3::ZERO, 1.0 / 60.0, true).y > 1.77);
        off.eye(Vec3::ZERO, 1.0 / 60.0, true);
        let drop = off.eye(Vec3::ZERO, 0.13, false).y - enabled.eye(Vec3::ZERO, 0.13, false).y;
        assert!((drop - 0.008).abs() < 0.0001);
    }
}
