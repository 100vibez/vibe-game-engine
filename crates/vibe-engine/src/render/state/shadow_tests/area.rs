//! The carried lamp case, with a large occluder 2 m from the source and a wall 1–30 m beyond it.
use std::f32::consts::TAU;

use glam::{Quat, Vec2, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::Transform;
use vibe_renderer::{Camera, PointLight};

use super::Harness;

const LAMP: Vec3 = Vec3::new(1.5, 0.0, 0.0);
const OCCLUDER: Vec3 = Vec3::new(-0.5, 0.0, -2.0);
const OCCLUDER_SIZE: Vec3 = Vec3::new(1.0, 4.0, 0.02);
const HEIGHT: f32 = 3.0;

#[derive(Clone, Copy, Debug)]
pub(super) enum Motion {
    Still,
    Sway,
    Turn,
    Camera,
    Walk,
}

/// The center of the camera's view is the right edge of the geometric shadow on the wall.
fn camera(distance: f32) -> Vec3 {
    Vec3::new(LAMP.x * (1.0 - distance / 2.0), 0.0, -2.2)
}

#[derive(Clone, Copy)]
pub(super) struct Pose {
    lamp: Vec3,
    radius: f32,
    occluder: Quat,
    camera: Vec3,
    distance: f32,
}

impl Pose {
    fn new(distance: f32, motion: Motion, frame: u32) -> Self {
        let t = frame as f32 * 0.27;
        let mut pose = Self {
            lamp: LAMP,
            radius: 0.05,
            occluder: Quat::IDENTITY,
            camera: camera(distance),
            distance,
        };
        match motion {
            Motion::Still => {}
            Motion::Sway => {
                pose.lamp.x += 0.025 * t.sin();
                pose.lamp.y += 0.015 * (t * 0.7).cos();
                pose.radius = 0.045 + 0.015 * (t * 0.4).sin();
            }
            Motion::Turn => pose.occluder = Quat::from_rotation_y(0.35 * t.sin()),
            Motion::Camera => pose.camera.x += frame as f32 * 0.025,
            Motion::Walk => {
                let phase = frame % 48;
                pose.lamp.x += (phase.min(48 - phase) as f32 - 12.0) * 0.025;
            }
        }
        pose
    }
}

pub(super) struct Area {
    lamp: Entity,
    occluder: Entity,
    camera: Entity,
    pub distance: f32,
}

impl Area {
    pub fn new(h: &mut Harness, receiver_distance: f32) -> Self {
        let distance = 2.0 + receiver_distance;
        let place = camera(distance);
        let camera = h.world.spawn((
            Transform::from_position(place),
            Camera::orthographic(HEIGHT, 0.01, 100.0),
        ));
        h.cube(
            Vec3::new(place.x, 0.0, -distance - 0.05),
            Vec3::new(20.0, 20.0, 0.1),
        );
        let occluder = h.cube(OCCLUDER, OCCLUDER_SIZE);
        let lamp = h.light(LAMP, 0.05);
        Self {
            lamp,
            occluder,
            camera,
            distance,
        }
    }

    pub fn pose(&self, h: &mut Harness, motion: Motion, frame: u32) -> Pose {
        let pose = Pose::new(self.distance, motion, frame);
        h.world
            .get_mut::<Transform>(self.lamp)
            .expect("lamp")
            .position = pose.lamp;
        h.world
            .get_mut::<PointLight>(self.lamp)
            .expect("radius")
            .radius = pose.radius;
        h.world
            .get_mut::<Transform>(self.occluder)
            .expect("occluder")
            .rotation = pose.occluder;
        h.world
            .get_mut::<Transform>(self.camera)
            .expect("camera")
            .position = pose.camera;
        pose
    }
}

fn intersects(start: Vec3, end: Vec3, inverse: Quat, half: Vec3) -> bool {
    let origin = inverse * (start - OCCLUDER);
    let direction = inverse * (end - start);
    let a = (-half - origin) / direction;
    let b = (half - origin) / direction;
    let lo = a.min(b).max_element();
    let hi = a.max(b).min_element();
    hi >= lo.max(0.0) && lo <= 1.0 && hi >= 0.0
}

/// Hammersley reference for the rectangular blocker, with 256 solid-angle samples of the
/// emitting sphere. The reference checks the segment against the analytic oriented box.
pub(super) fn reference(size: (u32, u32), pose: Pose) -> Vec<f32> {
    let disk: [Vec2; 256] = std::array::from_fn(|index| {
        let angle = TAU * (index as u32).reverse_bits() as f32 / (u32::MAX as f32 + 1.0);
        Vec2::new(angle.cos(), angle.sin()) * ((index as f32 + 0.5) / 256.0).sqrt()
    });
    let inverse = pose.occluder.inverse();
    let aspect = size.0 as f32 / size.1 as f32;
    (0..size.1)
        .flat_map(|y| (0..size.0).map(move |x| (x, y)))
        .map(|(x, y)| {
            let point = Vec3::new(
                pose.camera.x + ((x as f32 + 0.5) / size.0 as f32 - 0.5) * HEIGHT * aspect,
                (0.5 - (y as f32 + 0.5) / size.1 as f32) * HEIGHT,
                -pose.distance,
            );
            reference_pixel(point, pose, inverse, &disk)
        })
        .collect()
}

fn reference_pixel(point: Vec3, pose: Pose, inverse: Quat, disk: &[Vec2]) -> f32 {
    let center = pose.lamp - point;
    let distance = center.length();
    let axis = center / distance;
    let tangent = Vec3::Y.cross(axis).normalize();
    let bitangent = axis.cross(tangent);
    let half = OCCLUDER_SIZE * 0.5;
    if !intersects(point, pose.lamp, inverse, half + Vec3::splat(pose.radius)) {
        return 1.0;
    }
    let covered = [-1.0, 1.0].into_iter().all(|x| {
        [-1.0, 1.0].into_iter().all(|y| {
            let corner = pose.lamp + (tangent * x + bitangent * y) * pose.radius * 1.001;
            intersects(point, corner, inverse, half)
        })
    });
    if covered {
        return 0.0;
    }
    let ratio = pose.radius / distance;
    let cone = ratio * ratio / (1.0 + (1.0 - ratio * ratio).sqrt());
    let lit = disk
        .iter()
        .filter(|sample| {
            let delta = sample.length_squared() * cone;
            let sin2 = delta * (2.0 - delta);
            let radial = sample.normalize_or_zero();
            let direction =
                axis * (1.0 - delta) + (tangent * radial.x + bitangent * radial.y) * sin2.sqrt();
            let near = distance * (1.0 - delta)
                - (pose.radius * pose.radius - distance * distance * sin2)
                    .max(0.0)
                    .sqrt();
            !intersects(point, point + direction * near, inverse, half)
        })
        .count();
    lit as f32 / disk.len() as f32
}

#[test]
fn req_rnd_027_moving_lamp_range_keeps_history() {
    use vibe_renderer::rays::{RayPreference, RayShadowDenoiser};
    let run = |vary_range| -> Option<Vec<Vec<f32>>> {
        let mut h = Harness::new(
            (128, 128),
            RayPreference::Hardware,
            RayShadowDenoiser::AdaptiveFour,
        )?;
        let area = Area::new(&mut h, 10.0);
        area.pose(&mut h, Motion::Sway, 0);
        h.warm();
        while h.state.frame_index() < 16 {
            h.draw();
        }
        Some(
            (1..=8)
                .map(|frame| {
                    area.pose(&mut h, Motion::Sway, frame);
                    if vary_range {
                        h.world
                            .get_mut::<PointLight>(area.lamp)
                            .expect("moving lamp")
                            .range = 80.0 - frame as f32;
                    }
                    h.draw();
                    h.visibility().expect("moving visibility")
                })
                .collect(),
        )
    };
    let Some(fixed) = run(false) else {
        return;
    };
    let varying = run(true).expect("same hardware");
    assert_eq!(
        fixed, varying,
        "range changes beyond all receivers must keep the same ray history"
    );
}
