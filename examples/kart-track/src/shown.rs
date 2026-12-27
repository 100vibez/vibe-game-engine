//! What is drawn of the kart: a grey box on four wheels.
//!
//! The body that drives keeps its nose along its way. In a drift the box is drawn with its
//! nose turned into the bend, and its front wheels turned back along the way of the kart:
//! the tail that steps out is for the eye.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::f32::consts::FRAC_PI_2;

use vibe_engine::core::{Pose, StepPoses};
use vibe_engine::ecs::{Commands, Entity, Query, Res, Without};
use vibe_engine::physics::{VehicleDrive, VehicleState};
use vibe_engine::prelude::*;

use crate::game::Kart;
use crate::kart::{self, TYRE};

/// The size of the box, in metres: across, up and along.
const BODY: Vec3 = Vec3::new(1.1, 0.42, 1.92);
/// How high the middle of the box is over the ground at rest, in metres.
const BODY_HEIGHT: f32 = 0.52;
/// How wide a tyre is, in metres.
const TYRE_WIDTH: f32 = 0.3;

/// A part of the kart that is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// The box.
    Body,
    /// The wheel with this number: front left, front right, rear left, rear right.
    Wheel(usize),
}
component!(Shown);

/// Makes the parts that are drawn.
pub fn spawn(commands: &mut Commands) {
    let grey = |grey: f32| Material::color(Vec4::new(grey, grey, grey, 1.0));
    commands.spawn((
        Name::new("Kart body"),
        Shown::Body,
        Transform::default(),
        Mesh::cube(),
        grey(0.55),
    ));
    let tyre = PrimitiveType::Cylinder {
        radius: TYRE,
        height: TYRE_WIDTH,
    };
    for wheel in 0..4 {
        commands.spawn((
            Name::new("Kart wheel"),
            Shown::Wheel(wheel),
            Transform::default(),
            Mesh::primitive(tyre.clone()),
            grey(0.12),
        ));
    }
}

/// Which way the nose of the box points: that of the kart, turned by the drift.
#[must_use]
pub fn turn(kart: &Kart, body: Quat) -> Quat {
    body * Quat::from_rotation_y(kart.driver.shown_slip)
}

/// Where the body of the kart is in the picture, and how it is turned.
///
/// The engine draws a body between its two last steps, so that it moves in every picture of
/// a display that draws more pictures than the physics steps. The `Transform` of the body is
/// its pose after the last step: what follows the body in the picture and is not under it
/// takes this pose, or it stands still in the pictures without a step and jumps in the
/// others.
#[must_use]
pub fn drawn(poses: &StepPoses, fixed: &FixedTime, kart: Entity, transform: &Transform) -> Pose {
    let drawn = poses.drawn(kart, transform, fixed.interpolation());
    drawn.unwrap_or(Pose::of(transform))
}

/// Puts the parts where the kart is.
pub fn follow(
    poses: Res<StepPoses>,
    fixed: Res<FixedTime>,
    karts: Query<(
        Entity,
        &Kart,
        &Transform,
        &VehicleDrive,
        Option<&VehicleState>,
    )>,
    mut parts: Query<(&Shown, &mut Transform), Without<Kart>>,
) {
    let Some((entity, kart, transform, drive, state)) = karts.iter().next() else {
        return;
    };
    let body = drawn(&poses, &fixed, entity, transform);
    let turn = turn(kart, body.rotation);
    let tune = kart::tune();
    for (part, mut shown) in &mut parts {
        match *part {
            Shown::Body => {
                shown.position = body.position + turn * (Vec3::Y * BODY_HEIGHT);
                shown.rotation = turn;
                shown.scale = BODY;
            }
            Shown::Wheel(wheel) => {
                let travel = state
                    .and_then(|state| state.wheels.get(wheel))
                    .map_or(0.0, |wheel| wheel.travel);
                let steer = drive.wheels.get(wheel).map_or(0.0, |wheel| wheel.steer);
                // A front wheel rolls along the way of the kart, not along the nose that
                // is shown.
                let against = if wheel < 2 {
                    kart.driver.shown_slip
                } else {
                    0.0
                };
                let centre = tune.wheels[wheel].centre + Vec3::Y * travel;
                shown.position = body.position + turn * centre;
                shown.rotation = turn
                    * Quat::from_rotation_y(steer - against)
                    * Quat::from_rotation_z(FRAC_PI_2);
            }
        }
    }
}
