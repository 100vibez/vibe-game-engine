//! The boxes by which bodies take the light of the sky from what lies near them
//! (REQ-RND-171, ADR-0234).

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use serde::{Deserialize, Serialize};

/// Most boxes that a frame has. In a scene with more, those that look largest from the camera
/// count, and the last of them fade out before others take their place.
pub const MAX_BODIES: usize = 16;

/// How far the shade of a box reaches, as a multiple of the way from its middle to a corner.
const REACH: f32 = 2.0;

/// A box whose half diagonal looks smaller than this from the camera, as a part of its
/// distance, has no shade. It fades in up to twice of that.
const SMALLEST: f32 = 0.01;

/// A box that takes the light of the sky from the surfaces near it, for a body that moves.
///
/// Give a car the box of its body, from the underside up and without the wheels. The road
/// under and behind it then gets as dark as it should, also where it is wet and would mirror
/// the open sky. The picture does not show the underside of a body, so nothing else in the
/// frame can know of it.
///
/// The box follows its entity: its place, its turn and its scale. A body of several boxes has
/// an entity below it for each. Surfaces inside of the box keep their light. A frame has the
/// [`MAX_BODIES`] boxes that look largest from the camera.
///
/// ```
/// use glam::Vec3;
/// use vibe_renderer::BodyShade;
///
/// // A body 1.9 m wide and 4.4 m long, from 0.25 to 1.15 m over the road.
/// let car = BodyShade::new(Vec3::new(0.0, 0.7, 0.0), Vec3::new(0.95, 0.45, 2.2));
/// # assert_eq!(car.half_size.z, 2.2);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BodyShade {
    /// The middle of the box in the space of the entity, in metres.
    pub middle: Vec3,
    /// Half of the size of the box along X, Y and Z of the entity, in metres.
    pub half_size: Vec3,
}
vibe_core::component!(BodyShade);

impl Default for BodyShade {
    fn default() -> Self {
        Self::new(Vec3::ZERO, Vec3::splat(0.5))
    }
}

impl BodyShade {
    /// A box around `middle`, in the space of the entity.
    #[must_use]
    pub fn new(middle: Vec3, half_size: Vec3) -> Self {
        Self { middle, half_size }
    }
}

/// A box in the world, as the shaders read it (`Body` in `lights.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct BodyUniform {
    /// The rows of the matrix from the world to the space of the box, in metres.
    pub to_box: [[f32; 4]; 3],
    /// Half of the size (xyz) and how far the shade reaches (w), in metres.
    pub size: [f32; 4],
}

impl BodyUniform {
    /// The box of a body on an entity with the transform `transform`. `None` for one without
    /// a size or a place.
    #[must_use]
    pub fn of(body: &BodyShade, transform: &Mat4) -> Option<Self> {
        let (scale, turn, _) = transform.to_scale_rotation_translation();
        let size = (body.half_size * scale).abs();
        let middle = transform.transform_point3(body.middle);
        let is_usable = size.is_finite() && middle.is_finite() && turn.is_finite();
        if !is_usable || size.min_element() <= 0.0 {
            return None;
        }
        let to_box = Mat4::from_quat(turn.conjugate()) * Mat4::from_translation(-middle);
        let row = |i: usize| to_box.row(i).to_array();
        Some(Self {
            to_box: [row(0), row(1), row(2)],
            size: size.extend(size.length() * REACH).to_array(),
        })
    }

    /// How large the box looks from a place: its half diagonal over its distance.
    fn looks(&self, eye: Vec3) -> f32 {
        let part = |row: &[f32; 4]| Vec3::from_slice(row).dot(eye) + row[3];
        let away = Vec3::from_array(self.to_box.each_ref().map(part)).length();
        let half = Vec3::from_slice(&self.size).length();
        half / away.max(half)
    }
}

/// The boxes of a frame seen from `eye`, those that look largest first. One that is about to
/// leave the frame, because it is far away or because others look larger, reaches less far
/// and so goes without a step.
#[must_use]
pub fn choose_bodies(bodies: Vec<BodyUniform>, eye: Vec3) -> Vec<BodyUniform> {
    let mut seen: Vec<(f32, BodyUniform)> = bodies
        .into_iter()
        .map(|body| (body.looks(eye), body))
        .filter(|(looks, _)| *looks > SMALLEST)
        .collect();
    seen.sort_by(|a, b| b.0.total_cmp(&a.0));
    let left_out = seen.get(MAX_BODIES).map_or(0.0, |(looks, _)| *looks);
    seen.truncate(MAX_BODIES);
    let above = |looks: f32, from: f32, to: f32| ((looks - from) / (to - from)).clamp(0.0, 1.0);
    seen.into_iter()
        .map(|(looks, mut body)| {
            let near = above(looks, SMALLEST, 2.0 * SMALLEST);
            let kept = if left_out > 0.0 {
                above(looks, left_out, 1.25 * left_out)
            } else {
                1.0
            };
            body.size[3] *= near * kept;
            body
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    const CAR: BodyShade = BodyShade {
        middle: Vec3::new(0.0, 0.7, 0.0),
        half_size: Vec3::new(0.95, 0.45, 2.2),
    };

    fn at(x: f32) -> BodyUniform {
        let place = Mat4::from_translation(Vec3::new(x, 0.0, 0.0));
        BodyUniform::of(&CAR, &place).expect("a box")
    }

    #[test]
    fn req_rnd_171_the_shader_has_room_for_as_many_boxes() {
        let lights = include_str!("shaders/lights.wgsl");
        assert!(lights.contains(&format!("bodies: array<Body, {MAX_BODIES}>,")));
    }

    #[test]
    fn req_rnd_171_the_box_follows_the_place_the_turn_and_the_scale_of_its_entity() {
        let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let entity = Mat4::from_scale_rotation_translation(
            Vec3::splat(2.0),
            turn,
            Vec3::new(10.0, 1.0, 0.0),
        );
        let body = BodyUniform::of(&CAR, &entity).expect("a box");
        let size = Vec3::from_slice(&body.size);
        assert!(size.abs_diff_eq(CAR.half_size * 2.0, 1e-5), "{size}");
        // The front of the box, half of its length from its middle, along X of the world.
        let front = Vec3::new(10.0 + 4.4, 1.0 + 1.4, 0.0);
        let part = |row: &[f32; 4]| Vec3::from_slice(row).dot(front) + row[3];
        let place = Vec3::from_array(body.to_box.each_ref().map(part));
        assert!(place.abs_diff_eq(Vec3::new(0.0, 0.0, 4.4), 1e-4), "{place}");
    }

    #[test]
    fn req_rnd_171_a_box_without_a_size_or_a_place_is_none() {
        let flat = BodyShade::new(Vec3::ZERO, Vec3::new(1.0, 0.0, 1.0));
        assert_eq!(BodyUniform::of(&flat, &Mat4::IDENTITY), None);
        let lost = Mat4::from_translation(Vec3::splat(f32::NAN));
        assert_eq!(BodyUniform::of(&CAR, &lost), None);
    }

    #[test]
    fn req_rnd_171_the_boxes_that_look_largest_count_and_the_last_ones_fade() {
        let whole = at(0.0).size[3];
        let few = choose_bodies((1..=16).map(|i| at(i as f32 * 5.0)).collect(), Vec3::ZERO);
        assert!(
            few.iter().all(|body| body.size[3] == whole),
            "sixteen are whole"
        );
        let many = choose_bodies(
            (1..=40).rev().map(|i| at(i as f32 * 5.0)).collect(),
            Vec3::ZERO,
        );
        assert_eq!(many.len(), MAX_BODIES);
        assert_eq!(many[0], at(5.0), "the nearest is whole");
        let last = many[MAX_BODIES - 1].size[3];
        assert!(
            last > 0.0 && last < 0.5 * whole,
            "the last one reaches {last}"
        );
        assert!(
            choose_bodies(vec![at(1000.0)], Vec3::ZERO).is_empty(),
            "far away"
        );
    }
}
