//! The arithmetic of a vehicle, made of sums, products, divisions and square roots only.
//!
//! A processor gives the same bits for each of these on every machine. The sine and the
//! arc tangent of the standard library come from the library of the machine, and that may
//! round the last digit another way: one digit is enough for two machines to drive two
//! paths (REQ-PHYS-044).

use glam::{Quat, Vec3};

use std::f32::consts::FRAC_PI_2;

pub(super) use crate::exact::sin_cos;

/// The angle in radians whose tangent is `across / along`, for `along` of zero or more:
/// from a quarter turn to the left to a quarter turn to the right, to seven digits.
pub(super) fn angle_of(across: f32, along: f32) -> f32 {
    let wide = across.abs();
    if wide == 0.0 {
        return 0.0;
    }
    let angle = if wide <= along {
        arc_tangent(wide / along)
    } else {
        FRAC_PI_2 - arc_tangent(along / wide)
    };
    angle.copysign(across)
}

/// The arc tangent of a number from 0 to 1 (Abramowitz and Stegun 1964, "Handbook of
/// Mathematical Functions", 4.4.49: off by less than 2e-8).
fn arc_tangent(x: f32) -> f32 {
    let s = x * x;
    let sum = 0.002_866_225_8;
    let sum = sum * s - 0.016_165_737;
    let sum = sum * s + 0.042_909_615;
    let sum = sum * s - 0.075_289_64;
    let sum = sum * s + 0.106_562_64;
    let sum = sum * s - 0.142_089;
    let sum = sum * s + 0.199_935_51;
    let sum = sum * s - 0.333_331_47;
    x + x * s * sum
}

/// A vector of the body in the world: turned by the rotation of the body. Written out, so
/// that every machine does the same sums in the same order.
pub(super) fn turned(rotation: Quat, vector: Vec3) -> Vec3 {
    let axis = Vec3::new(rotation.x, rotation.y, rotation.z);
    let once = axis.cross(vector);
    let twice = axis.cross(once);
    vector + (once * rotation.w + twice) * 2.0
}

/// The vector with a length of one, or `None` for one that is too short to have a
/// direction.
pub(super) fn unit(vector: Vec3) -> Option<Vec3> {
    let square = vector.dot(vector);
    (square > 1.0e-12).then(|| vector / square.sqrt())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_angle_is_that_of_the_machine_to_seven_digits() {
        for step in -400..=400 {
            let across = step as f32 * 0.05;
            for along in [0.0, 0.3, 1.0, 7.0, 22.0] {
                let angle = angle_of(across, along);
                let wanted = across.atan2(along);
                assert!((angle - wanted).abs() < 5.0e-7, "{across}/{along}: {angle}");
            }
        }
    }

    #[test]
    fn a_vector_is_turned_as_the_rotation_turns_it() {
        let rotation = Quat::from_euler(glam::EulerRot::YXZ, 0.7, -0.3, 1.9);
        let vector = Vec3::new(0.4, -2.0, 1.1);
        let wanted = rotation * vector;
        assert!((turned(rotation, vector) - wanted).length() < 1.0e-6);
    }

    #[test]
    fn a_vector_without_a_length_has_no_direction() {
        assert_eq!(unit(Vec3::ZERO), None);
        assert_eq!(
            unit(Vec3::new(0.0, 3.0, 4.0)),
            Some(Vec3::new(0.0, 0.6, 0.8))
        );
    }
}
