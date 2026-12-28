//! What is drawn of the car: its models, or where they are not there a box on four wheels.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::f32::consts::{FRAC_PI_2, PI};

use vibe_engine::core::StepPoses;
use vibe_engine::ecs::{Commands, Entity, Query, Res, With, Without};
use vibe_engine::physics::{VehicleDrive, VehicleState};
use vibe_engine::prelude::*;

use crate::car;
use crate::chase::drawn;
use crate::game::{Car, Driven, Plain};
use crate::scenery::{self, CarPose, Kits};

/// How wide a tyre is, in metres.
const TYRE_WIDTH: f32 = 0.3;
/// The copper of the box.
const COPPER: Vec4 = Vec4::new(0.72, 0.36, 0.2, 1.0);

/// A part of the car that is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// The box.
    Body,
    /// The wheel with this number: front left, front right, rear left, rear right.
    Wheel(usize),
}
component!(Shown);

/// Makes the plain parts.
pub fn spawn(commands: &mut Commands) {
    commands.spawn((
        Name::new("Car body"),
        Shown::Body,
        Transform::default(),
        Mesh::cube(),
        Material::color(COPPER),
    ));
    for (wheel, tuned) in car::tune().wheels.iter().enumerate() {
        let tyre = PrimitiveType::Cylinder {
            radius: tuned.radius,
            height: TYRE_WIDTH,
        };
        commands.spawn((
            Name::new("Car wheel"),
            Shown::Wheel(wheel),
            Transform::default(),
            Mesh::primitive(tyre),
            Material::color(Vec4::new(0.05, 0.05, 0.05, 1.0)),
        ));
    }
}

/// Puts the parts where the car is in the picture.
pub fn follow(
    poses: Res<StepPoses>,
    fixed: Res<FixedTime>,
    cars: Query<(Entity, &Transform, &VehicleDrive, Option<&VehicleState>), With<Car>>,
    mut parts: Query<(&Shown, &mut Transform), Without<Car>>,
) {
    let Some((entity, transform, drive, state)) = cars.iter().next() else {
        return;
    };
    let body = drawn(&poses, &fixed, entity, transform);
    let tune = car::tune();
    let (wide, high, long, floor) = car::BODY;
    // The box is lower than the body: the roof of a two-seater is a small part of it.
    let tall = (high - floor) * 0.7;
    for (part, mut shown) in &mut parts {
        match *part {
            Shown::Body => {
                shown.position = body.position + body.rotation * (Vec3::Y * (floor + tall / 2.0));
                shown.rotation = body.rotation;
                shown.scale = Vec3::new(wide - 0.2, tall, long);
            }
            Shown::Wheel(wheel) => {
                let travel = state
                    .and_then(|state| state.wheels.get(wheel))
                    .map_or(0.0, |wheel| wheel.travel);
                let steer = drive.wheels.get(wheel).map_or(0.0, |wheel| wheel.steer);
                let centre = tune.wheels[wheel].centre + Vec3::Y * travel;
                shown.position = body.position + body.rotation * centre;
                shown.rotation =
                    body.rotation * Quat::from_rotation_y(steer) * Quat::from_rotation_z(FRAC_PI_2);
            }
        }
    }
}

/// The root of the models of the car.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Models(pub Entity);
resource!(Models);

/// How far the steering wheel turns for a turn of the inner front wheel: 44 degrees at the
/// full lock of 32, so that both hands stay on it.
const STEERING_WHEEL: f32 = 44.0 / 32.0;

/// Places the models of the road and of the car, when their kits are found, and adds the
/// systems that move the car's. Says which plain parts are still drawn.
pub fn dress(app: &mut App) -> Plain {
    let Some(kits) = Kits::find() else {
        log::info!("no folder of kits: the road is plain and the car is a box");
        return Plain::default();
    };
    app.insert_resource(kits.root());
    let pieces = scenery::pieces(&kits);
    let pavement = pieces.as_deref().ok().and_then(crate::drawn::last_pavement);
    if let Some(file) = pavement {
        app.insert_resource(crate::drawn::Pavement(file));
    }
    if let Some(runoff) = pieces.as_deref().ok().and_then(crate::drawn::KitRunoff::of) {
        app.insert_resource(runoff);
    }
    let world = app.world_mut();
    let placed = pieces.and_then(|pieces| {
        scenery::place(world, pieces);
        scenery::place_lamp(world, &kits)?;
        scenery::place_car(world, &kits)
    });
    match placed {
        Ok(root) => {
            // The red of the tail lamps on the wet road behind the car.
            crate::look::light_tail_lamps(app.world_mut(), root);
            app.insert_resource(Models(root));
            app.add_system(follow_with_models);
            app.add_system(scenery::pose_car);
            app.add_system(scenery::choose_view);
            Plain {
                road: false,
                car: false,
            }
        }
        Err(error) => {
            log::warn!("the kits are not placed: {error}");
            Plain::default()
        }
    }
}

/// Puts the models of the car where the car is in the picture, and says how its parts
/// stand. The models have their nose along +Z: half a turn from the body of the physics.
pub fn follow_with_models(
    step: (Res<StepPoses>, Res<FixedTime>),
    driven: Res<Driven>,
    models: Res<Models>,
    cars: Query<(Entity, &Transform), With<Car>>,
    mut roots: Query<(&mut Transform, &mut CarPose), Without<Car>>,
) {
    let Some((entity, transform)) = cars.iter().next() else {
        return;
    };
    let Some((mut root, mut pose)) = roots.get_mut(models.0) else {
        return;
    };
    let body = drawn(&step.0, &step.1, entity, transform);
    root.position = body.position;
    root.rotation = body.rotation * Quat::from_rotation_y(PI);
    *pose = CarPose {
        travel: driven.travel,
        steer: f32::midpoint(driven.steers[0], driven.steers[1]),
        rolled: driven.rolled,
        steering_wheel: driven.steer * STEERING_WHEEL,
        rpm: driven.rpm,
    };
}
