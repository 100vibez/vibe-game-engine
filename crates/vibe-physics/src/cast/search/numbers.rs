//! From the numbers of the library to exact ones, and back.

use glam::{DQuat, DVec3};

use crate::rapier::math::{Pose, Vector};
use crate::rapier::parry::shape::Shape;

/// The size of a shape with round sides that has no exact points, and else zero.
#[cfg(dim3)]
pub(super) fn round_size(shape: &dyn Shape) -> f64 {
    let cylinder = shape.as_cylinder().map(|it| it.radius.max(it.half_height));
    let cone = shape.as_cone().map(|it| it.radius.max(it.half_height));
    cylinder.or(cone).map_or(0.0, f64::from)
}

#[cfg(dim2)]
pub(super) fn round_size(_: &dyn Shape) -> f64 {
    0.0
}

#[cfg(dim3)]
pub(super) fn exact(point: Vector) -> DVec3 {
    point.into()
}

#[cfg(dim2)]
pub(super) fn exact(point: Vector) -> DVec3 {
    DVec3::new(point.x.into(), point.y.into(), 0.0)
}

#[cfg(dim3)]
pub(super) fn rounded(point: DVec3) -> Vector {
    point.as_vec3()
}

#[cfg(dim2)]
pub(super) fn rounded(point: DVec3) -> Vector {
    point.truncate().as_vec2()
}

#[cfg(dim3)]
pub(super) fn exact_turn(pose: &Pose) -> DQuat {
    pose.rotation.as_dquat().normalize()
}

#[cfg(dim2)]
pub(super) fn exact_turn(pose: &Pose) -> DQuat {
    // The turn about Z by the angle whose cosine and sine the pose holds, from the half
    // angle by square roots alone: an arc tangent would come from the library of the
    // machine (REQ-PHYS-044).
    let (re, im) = (f64::from(pose.rotation.re), f64::from(pose.rotation.im));
    let length = (re * re + im * im).sqrt();
    let (cosine, sine) = (re / length, im / length);
    // Each half from the sum that loses no digits, the other half from it.
    let (half_sine, half_cosine) = if cosine >= 0.0 {
        let half_cosine = f64::midpoint(1.0, cosine).sqrt();
        (sine / (2.0 * half_cosine), half_cosine)
    } else {
        let half_sine = f64::midpoint(1.0, -cosine).sqrt();
        (half_sine.copysign(sine), sine.abs() / (2.0 * half_sine))
    };
    DQuat::from_xyzw(0.0, 0.0, half_sine, half_cosine).normalize()
}

/// A normal in the numbers of the library. What is less than the rounding of a part of the
/// length 1 is noise, and is left out: a level side has a level normal.
pub(super) fn rounded_normal(normal: DVec3) -> Vector {
    const STEPS_OF_ONE: f64 = 16_777_216.0;
    rounded((normal * STEPS_OF_ONE).round() / STEPS_OF_ONE)
}
