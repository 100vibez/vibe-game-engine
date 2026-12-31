//! What is drawn of the car: its models, or where they are not there a box on four wheels.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::f32::consts::{FRAC_PI_2, PI};

use vibe_engine::core::StepPoses;
use vibe_engine::ecs::{
    Commands, Entity, Inactive, OptionalRes, Query, Res, ResMut, With, Without, World,
};
use vibe_engine::physics::{VehicleDrive, VehicleState};
use vibe_engine::prelude::*;
use vibe_engine::renderer::MeshShadow;

use crate::car;
use crate::chase::{drawn, Chase};
use crate::game::{Car, Driven, Plain};
use crate::scenery::{self, CarPose, CarView, Kits};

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
                let middle = Vec3::new(0.0, floor + tall / 2.0, -car::overhang());
                shown.position = body.position + body.rotation * middle;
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
pub const STEERING_WHEEL: f32 = 44.0 / 32.0;

/// While this is in a game before its plugins, nothing of it is drawn: no model is read, and
/// no plain part is made. For a drive without a window.
#[derive(Debug, Clone, Copy, Default)]
pub struct Unseen;
resource!(Unseen);

/// Places the models of the road and of the car, when their kits are found, and adds the
/// systems that move the car's. Says which plain parts are still drawn.
pub fn dress(app: &mut App) -> Plain {
    if app.world().contains_resource::<Unseen>() {
        return Plain {
            road: false,
            car: false,
        };
    }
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
            shrink_the_outside(app.world_mut());
            app.insert_resource(Reading::default());
            app.insert_resource(InView::default());
            app.add_system(choose_view.before(crate::chase::follow));
            // The seat is exposed brighter than the road from outside.
            crate::look::set_up(app);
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

/// The size of a part of the outside view while the models are read: too small to be seen
/// from the seat, where the eye is inside the head and behind the glass of the body.
const UNSEEN: f32 = 0.001;
/// The frames after which nothing is waited for, if the engine never read anything.
const PATIENCE: u32 = 30;
/// The frames from the first choice of the view to the true size of the parts: the parts
/// that are not of the view are off by then.
const SWITCHED: u32 = 3;

/// How far the reading of the models of the car is.
///
/// The body and the head are drawn only from outside, and the engine reads a model when a
/// part with it is first on. The drive begins in the seat. So the parts of the outside view
/// stay on until everything is read, too small to be seen: they are read before the drive,
/// with all the rest, and not at the first change of view in the middle of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Reading {
    /// The frames so far, and whether the engine was seen to read in one of them.
    waited: u32,
    was_busy: bool,
    /// The frames since the view was first chosen.
    chosen: Option<u32>,
    /// The parts have their size.
    is_done: bool,
}
resource!(Reading);

/// The view that the parts of the car are in, in this frame.
///
/// The engine switches a part on or off between two frames, so the parts follow the choice
/// of the camera a frame late, and the eye waits for them: no frame shows the car from
/// behind without its body, or the body around the eye of the driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InView {
    /// The parts that are on are those of the seat.
    pub seat: bool,
    /// What was asked of the engine in this frame: the parts of the next one.
    asked: bool,
}
resource!(InView);

/// What a frame does with the parts of the two views.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Nothing: the models are still read.
    Wait,
    /// The parts of the view of the camera are on, the others off.
    Choose,
    /// The same, and before it the parts of the outside view get their size.
    Grow,
}

impl Reading {
    /// One frame, in which the engine reads or is `idle`.
    fn step(&mut self, idle: bool) -> Step {
        if self.is_done {
            return Step::Choose;
        }
        if let Some(frames) = self.chosen.as_mut() {
            *frames += 1;
            self.is_done = *frames >= SWITCHED;
            return if self.is_done {
                Step::Grow
            } else {
                Step::Choose
            };
        }
        self.waited += 1;
        self.was_busy |= !idle;
        if idle && (self.was_busy || self.waited > PATIENCE) {
            self.chosen = Some(0);
            return Step::Choose;
        }
        Step::Wait
    }
}

/// Makes the parts of the outside view too small to be seen, for the time of the reading.
fn shrink_the_outside(world: &mut World) {
    let mut parts = world.query::<(&CarView, &mut Transform)>();
    for (view, mut place) in parts.iter_mut(world) {
        if *view == CarView::Outside {
            place.scale = Vec3::splat(UNSEEN);
        }
    }
}

/// Follows the choice of the camera with the parts of the car, once its models are read,
/// and says which view they are in now.
fn choose_view(
    queue: OptionalRes<AssetQueue>,
    mut state: (ResMut<Reading>, ResMut<InView>),
    chase: Res<Chase>,
    mut sized: Query<(&CarView, &mut Transform, Option<&Inactive>)>,
    parts: Query<(Entity, &CarView, Option<&Inactive>)>,
    commands: Commands,
) {
    let step = state.0.step(queue.get().is_none_or(AssetQueue::is_idle));
    // While the models are read the parts of both views are on.
    let seat = if step == Step::Wait {
        chase.from_the_seat()
    } else {
        state.1.asked
    };
    *state.1 = InView {
        seat,
        asked: chase.from_the_seat(),
    };
    if step == Step::Wait {
        return;
    }
    if step == Step::Grow {
        for (view, mut place, _) in &mut sized {
            if *view == CarView::Outside {
                place.scale = Vec3::ONE;
            }
        }
    }
    scenery::choose_view(chase, parts, commands);
}

/// Leaves the body of the car out of the picture where its view has none, and keeps its
/// shadow: at the bumper the eye is inside the body.
pub fn hide_the_body(chase: Res<Chase>, mut parts: Query<(&CarView, &mut Mesh)>) {
    let is_seen = chase.fixed.is_some() || chase.drawn().shows_the_body();
    for (of, mut mesh) in &mut parts {
        let shadow = shadow_of(*of, is_seen);
        if mesh.shadow != shadow {
            mesh.shadow = shadow;
        }
    }
}

/// How a part of a view is drawn when the body is in the picture, or is not.
#[must_use]
pub const fn shadow_of(part: CarView, is_seen: bool) -> MeshShadow {
    match part {
        CarView::Outside if !is_seen => MeshShadow::Only,
        CarView::Outside | CarView::Seat => MeshShadow::Casts,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_is_chosen_when_the_models_are_read() {
        let mut reading = Reading::default();
        // The first frame asks for the models, then the engine reads.
        assert_eq!(reading.step(true), Step::Wait);
        assert_eq!(reading.step(false), Step::Wait);
        assert_eq!(reading.step(false), Step::Wait);
        // Read: the view is chosen, and the parts grow when the others are off.
        assert_eq!(reading.step(true), Step::Choose);
        assert_eq!(reading.step(true), Step::Choose);
        assert_eq!(reading.step(true), Step::Choose);
        assert_eq!(reading.step(true), Step::Grow);
        // A model that is read later, a picture of the film, does not undo it.
        assert_eq!(reading.step(false), Step::Choose);
    }

    #[test]
    fn a_car_that_reads_nothing_does_not_wait_for_ever() {
        let mut reading = Reading::default();
        let waits = (0..PATIENCE).all(|_| reading.step(true) == Step::Wait);
        assert!(waits);
        assert_eq!(reading.step(true), Step::Choose);
    }
}
