//! The program around the car: the road in the world, the keys, the reset, and what the
//! car does for those that show it and let it be heard.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::f32::consts::TAU;

use vibe_engine::core::{FixedTime, PhysicsSystems};
use vibe_engine::ecs::{
    Commands, Entity, OptionalRes, OptionalResMut, Query, Res, ResMut, SystemOrder,
};
use vibe_engine::input::Gamepads;
use vibe_engine::physics::{PhysicsWorld, Vehicle, VehicleDrive, VehicleState, Velocity};
use vibe_engine::prelude::*;

use crate::autopilot::Autopilot;
use crate::chase::{Chase, CHECKS};
use crate::driving::{is_backwards, Controls, Driver, KeySteering};
use crate::gamepad::Asked;
use crate::gearbox::Gear;
use crate::road::Course;
use crate::route::{self, Route};
use crate::sound::wall;
use crate::views;
use crate::{boom, car, chase, collision, drawn, film, flow, pace, pointer, road, screen, shown};

/// How far before where it is the car is put back on the road, in metres.
const BACK: f64 = 8.0;
/// How far under the road the car is when it is put back by itself, in metres.
const FALLEN: f64 = 7.0;
/// The frames without anything solid under the car after which it is put back by itself:
/// a twentieth of a second, in which it has not fallen a hand.
const OFF_THE_GROUND: u8 = 3;
/// Adds the road, the car and their systems to a game.
pub struct CopperCutPlugin;

impl Plugin for CopperCutPlugin {
    fn build(&self, app: &mut App) {
        let route = on_a_route(app);
        if route.is_none() {
            app.insert_resource(Course::first_drive());
        }
        app.insert_resource(Keys::default());
        app.insert_resource(Waited::default());
        app.insert_resource(Chase::default());
        app.insert_resource(Driven::default());
        app.insert_resource(EngineNow::default());
        let plain = shown::dress(app);
        app.insert_resource(plain);
        drawn::set_up(app);
        app.add_system(place_car.before(read_keys));
        app.add_system(read_keys);
        if !film::is_asked() && !pace::is_asked() {
            flow::set_up(app, route);
            pointer::set_up(app);
        }
        app.add_system_in(Phase::FixedStep, drive.before(PhysicsSystems::Dim3));
        app.add_system_in(Phase::FixedStep, read_car.after(PhysicsSystems::Dim3));
        app.add_system(shown::follow);
        app.add_system(boom::look_around.before(chase::follow));
        app.add_system(chase::follow);
        app.add_system(shown::hide_the_body.after(chase::follow));
        screen::set_up(app);
        film::set_up(app);
        pace::set_up(app);
    }
}

/// Puts the route of the pack that `COPPER_ROUTE` names into a game, with its road and its
/// solid things. Returns the station at which its drive ends. Without the variable, or
/// with a pack that cannot be read, the game has neither, and the road is that of the
/// first drive.
fn on_a_route(app: &mut App) -> Option<f64> {
    let folder = route::folder()?;
    let solids = collision::read(&collision::folder_of(&folder));
    let (route, solids) = match (route::read(&folder), solids) {
        (Ok(route), Ok(solids)) => (route, solids),
        (Err(error), _) | (_, Err(error)) => {
            log::error!("the route is not read, the road is that of the first drive: {error}");
            return None;
        }
    };
    let end = route.end;
    app.insert_resource(route.course.clone());
    app.insert_resource(route);
    app.insert_resource(solids);
    Some(end)
}

/// Where a car is put: at the start, or back on the road at a station of the survey. On
/// the route of a pack, or on the road of the first drive.
pub(crate) fn put(route: Option<&Route>, surveyed: Option<f64>) -> Transform {
    match (route, surveyed) {
        (Some(route), Some(station)) => route.recovery(station),
        (Some(route), None) => route.start,
        (None, station) => road::recovery(station.unwrap_or(road::START)),
    }
}

/// What the keys ask for.
#[derive(Debug, Clone, Copy, Default)]
pub struct Keys {
    /// The controls of the car.
    pub controls: Controls,
    /// Where the keys have turned the steering.
    pub steering: KeySteering,
    /// Whether the driver that follows the right lane drives.
    pub autopilot: bool,
    /// What the gamepad asked for in the frame before.
    pub(crate) pad: Asked,
    /// Whether the car is put back on the road in this frame, a little before where it is.
    pub back_on_road: bool,
    /// Whether the car goes back to the start in this frame.
    pub back_to_start: bool,
    /// The fixed eye of the design that is asked for in this frame: the car is put at its
    /// station, and the camera where the sheet has it. No key asks for it, only the program
    /// that draws those pictures, which also takes it back in the next frame.
    pub check: Option<usize>,
}
resource!(Keys);

/// Which plain parts are drawn: the plain road of the first 420 m, and the box on four
/// wheels. Both are off where the models of the road and of the car stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Plain {
    /// The plain road of the first 420 m is drawn.
    pub road: bool,
    /// The box on four wheels is drawn.
    pub car: bool,
}
resource!(Plain);

impl Default for Plain {
    fn default() -> Self {
        Self {
            road: true,
            car: true,
        }
    }
}

/// The frames that the program has waited for the ground before it puts the car on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Waited(u32);
resource!(Waited);

/// The car: its driver, and where it is on the road.
#[derive(Debug, Clone, Copy, Default)]
pub struct Car {
    /// The driver's side of the car.
    pub driver: Driver,
    /// What the driver did in the last step.
    pub controls: Controls,
    /// The station of the car on the road of the engine ([`Course::surveyed`] gives that of
    /// the survey).
    pub station: Option<f64>,
    /// How far it is to the right of the middle of the road, in metres.
    pub right: f64,
    /// How far each wheel has rolled, in radians of one turn.
    pub rolled: [f32; 4],
    /// The frames for which nothing solid has been under it.
    pub off_the_ground: u8,
}
component!(Car);

/// What the car does, after each step: for the dial, the screen, the sound and the models
/// of the car. The wheels are in the order front left, front right, rear left, rear right.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Driven {
    /// How fast the engine turns, in turns a minute: one number for the dial and the sound.
    pub rpm: f32,
    /// The gear that is engaged. In a change it is still the one that is left.
    pub gear: Gear,
    /// Whether the gearbox is in the 90 ms of a change, without drive.
    pub in_change: bool,
    /// The throttle and the brake of the driver, from 0 to 1.
    pub throttle: f32,
    /// The brake.
    pub brake: f32,
    /// What the engine pushes the car with, in N: negative backwards.
    pub drive: f32,
    /// The angle of the inner front wheel, in radians: positive to the left.
    pub steer: f32,
    /// The angle of each wheel, in radians: positive to the left.
    pub steers: [f32; 4],
    /// The speed along the nose, in m/s.
    pub speed: f32,
    /// The station of the survey at the middle between the axles, and at the front and
    /// the rear axle.
    pub station: f64,
    /// The stations of the front and of the rear axle.
    pub axles: [f64; 2],
    /// How far the car is to the right of the middle of the road, in metres.
    pub right: f64,
    /// The load on each wheel, in N.
    pub loads: [f32; 4],
    /// How far each wheel is pushed in from its rest, in metres.
    pub travel: [f32; 4],
    /// How far each wheel has rolled, in radians of one turn.
    pub rolled: [f32; 4],
}
resource!(Driven);

/// What the engine does, after each step: for the sound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EngineNow {
    /// How fast it turns, in turns a minute: the same number as the dial has. It idles at
    /// 950.
    pub rpm: f32,
    /// How much of what it can give reaches the wheels, from 0 to 1: 0 with the throttle
    /// released, while braking, and in a change of gear.
    pub torque: f32,
    /// Whether the gearbox is in the 90 ms of a change, without drive.
    pub is_shifting: bool,
}
resource!(EngineNow);

impl Default for EngineNow {
    fn default() -> Self {
        Self {
            rpm: crate::gearbox::TURNS.0,
            torque: 0.0,
            is_shifting: false,
        }
    }
}

/// Where the car is put in this frame, if it is put anywhere.
fn put_back(
    keys: &Keys,
    (course, route): (&Course, Option<&Route>),
    car: &Car,
    place: Vec3,
) -> Option<Transform> {
    if let Some(check) = keys.check.and_then(|check| CHECKS.get(check)) {
        return Some(chase::stands(check));
    }
    if keys.back_to_start {
        return Some(put(route, None));
    }
    let station = car.station?;
    let fallen = course
        .road
        .place_of(place.as_dvec3(), Some((station, 20.0)));
    let before = course.surveyed(station) - BACK;
    let has_left = car.off_the_ground >= OFF_THE_GROUND || fallen.height < -FALLEN;
    (keys.back_on_road || has_left).then(|| put(route, Some(before)))
}

/// Puts the car on the road once the ground is there, and back on it when asked, or when
/// it has left the ground: at once, before it falls.
fn place_car(
    (colliders, solid): (Res<ModelColliders>, Res<PhysicsWorld>),
    keys: Res<Keys>,
    (course, route): (Res<Course>, OptionalRes<Route>),
    is_plain: Res<Plain>,
    mut cars: Query<(Entity, &mut Car, &mut Transform, &mut Velocity)>,
    mut state: (
        ResMut<Waited>,
        ResMut<Chase>,
        OptionalResMut<flow::dip::Dip>,
    ),
    mut commands: Commands,
) {
    let (waited, chase) = (&mut state.0, &mut state.1);
    if let Some((entity, mut car, mut transform, mut velocity)) = cars.iter_mut().next() {
        let is_over = collision::is_over_ground(&solid, entity, transform.position);
        car.off_the_ground = if is_over {
            0
        } else {
            car.off_the_ground.saturating_add(1)
        };
        let on = (&*course, route.get());
        if let Some(pose) = put_back(&keys, on, &car, transform.position) {
            *car = Car::default();
            *transform = pose;
            *velocity = Velocity::default();
            chase.seed();
            // An eye of the design is put here too, and its picture is not to be dark.
            if let (Some(dip), None) = (state.2.get_mut(), keys.check) {
                dip.put();
            }
        }
        if let Some(check) = keys.check.and_then(|check| CHECKS.get(check)) {
            chase.stand_at(check);
        }
        return;
    }
    // The ground is cooked on a thread. A car that is there before it falls through.
    waited.0 += 1;
    if waited.0 < 5 || !colliders.is_idle() {
        return;
    }
    commands.spawn((
        Name::new("Car"),
        put(route.get(), None),
        RigidBodyType::Dynamic,
        wall::heard(car::shell()),
        car::mass(),
        car::tune(),
        VehicleDrive::default(),
        Velocity::default(),
        Car::default(),
    ));
    if is_plain.car {
        shown::spawn(&mut commands);
    }
}

/// The keys that drive the car. A fresh press of one takes it back from the program.
const DRIVES: [KeyCode; 8] = [
    KeyCode::W,
    KeyCode::S,
    KeyCode::A,
    KeyCode::D,
    KeyCode::ArrowUp,
    KeyCode::ArrowDown,
    KeyCode::ArrowLeft,
    KeyCode::ArrowRight,
];

/// Reads the keys and the gamepad.
pub(crate) fn read_keys(
    (keyboard, pads): (Res<Keyboard>, Res<Gamepads>),
    (time, driven): (Res<Time>, Res<Driven>),
    mut keys: ResMut<Keys>,
    mut chase: ResMut<Chase>,
    mut block: ResMut<screen::Block>,
) {
    let held = |a: KeyCode, b: KeyCode| keyboard.pressed(a) || keyboard.pressed(b);
    let axis = |plus: bool, minus: bool| f32::from(u8::from(plus)) - f32::from(u8::from(minus));
    let left = held(KeyCode::ArrowLeft, KeyCode::A);
    let right = held(KeyCode::ArrowRight, KeyCode::D);
    let turned = axis(left, right);
    let pad = Asked::of(&pads);
    let by_keys = Controls {
        steer: keys.steering.step(turned, driven.speed, time.delta_secs()),
        throttle: axis(held(KeyCode::ArrowUp, KeyCode::W), false),
        brake: axis(held(KeyCode::ArrowDown, KeyCode::S), false),
    };
    keys.controls = pad.with(by_keys, driven.speed);
    let before = std::mem::replace(&mut keys.pad, pad);
    if keyboard.just_pressed(KeyCode::P) {
        keys.autopilot = !keys.autopilot;
    } else if DRIVES.iter().any(|key| keyboard.just_pressed(*key)) || pad.takes_over(&before) {
        keys.autopilot = false;
    }
    if let Some(view) = views::by_key(&keyboard, chase.view()) {
        chase.choose(view);
    } else if pad.next_view {
        let next = chase.view().on(1);
        chase.choose(next);
    }
    if keyboard.just_pressed(KeyCode::H) {
        block.speed = !block.speed;
    }
    if keyboard.just_pressed(KeyCode::N) {
        block.numbers = !block.numbers;
    }
    keys.back_on_road = keyboard.just_pressed(KeyCode::R) || pad.back_on_road;
    keys.back_to_start = keyboard.just_pressed(KeyCode::Backspace) || pad.to_start;
}

/// Asks the wheels of the car for what its driver wants, before each step.
fn drive(
    (course, route): (Res<Course>, OptionalRes<Route>),
    keys: Res<Keys>,
    time: Res<FixedTime>,
    mut cars: Query<(
        &mut Car,
        &Transform,
        &Velocity,
        Option<&VehicleState>,
        &mut VehicleDrive,
        &mut Vehicle,
    )>,
) {
    for (mut car, transform, velocity, state, mut asked, mut tyres) in &mut cars {
        let forward = transform.forward();
        let speed = velocity.linear.dot(forward);
        let nose = (transform.position.as_dvec3(), forward.as_dvec3());
        let controls = match car.station {
            Some(station) if keys.autopilot => {
                let driver = match route.get() {
                    Some(on) => Autopilot::to_the_end(&course, on.lane, on.end, station),
                    None => Autopilot::proof_run(&course),
                };
                driver.controls(station, nose, speed)
            }
            _ => keys.controls,
        };
        car.controls = controls;
        let sharing = car::sharing(controls.brake > 0.0 && !is_backwards(controls, speed));
        if tyres.sharing != sharing {
            tyres.sharing = sharing;
        }
        *asked = car
            .driver
            .step(controls, speed, state, time.step().as_secs_f32());
    }
}

/// What the engine does, for the sound.
pub(crate) fn engine_now(car: &Car) -> EngineNow {
    let gearbox = car.driver.gearbox;
    let steered = car.driver.steer;
    let pedal = match gearbox.gear {
        Gear::Reverse => car.controls.brake,
        Gear::Forward(_) if car.controls.brake > 0.0 => 0.0,
        Gear::Forward(_) => car.controls.throttle * (1.0 - 0.75 * steered * steered),
    };
    let is_shifting = gearbox.change.is_some();
    EngineNow {
        rpm: gearbox.rpm,
        torque: if is_shifting {
            0.0
        } else {
            pedal.clamp(0.0, 1.0)
        },
        is_shifting,
    }
}

/// Rolls the wheels of the car by one step, and reads their loads and their travel.
fn read_wheels(car: &mut Car, state: Option<&VehicleState>, step: f32) -> ([f32; 4], [f32; 4]) {
    let tune = car::tune();
    let wheels = state.map_or(&[][..], |state| &state.wheels);
    let (mut loads, mut travel) = ([0.0; 4], [0.0; 4]);
    for (wheel, seen) in wheels.iter().enumerate().take(4) {
        let turned = seen.speed / tune.wheels[wheel].radius * step;
        car.rolled[wheel] = (car.rolled[wheel] + turned) % TAU;
        (loads[wheel], travel[wheel]) = (seen.load, seen.travel);
    }
    (loads, travel)
}

/// Finds the car on the road after each step, and says what it does.
pub(crate) fn read_car(
    course: Res<Course>,
    time: Res<FixedTime>,
    mut says: (ResMut<Driven>, ResMut<EngineNow>),
    mut cars: Query<(
        &mut Car,
        &Transform,
        &Velocity,
        &VehicleDrive,
        Option<&VehicleState>,
    )>,
) {
    let Some((mut car, transform, velocity, asked, state)) = cars.iter_mut().next() else {
        return;
    };
    let near = car.station.map(|station| (station, 20.0));
    let place = course.road.place_of(transform.position.as_dvec3(), near);
    car.station = Some(place.station);
    car.right = place.right;
    let (loads, travel) = read_wheels(&mut car, state, time.step().as_secs_f32());
    let mut steers = [0.0; 4];
    for (steer, wheel) in steers.iter_mut().zip(&asked.wheels) {
        *steer = wheel.steer;
    }
    let inner = if steers[0].abs() > steers[1].abs() {
        0
    } else {
        1
    };
    let half = f64::from(car::WHEELBASE) / 2.0;
    let axles = [place.station + half, place.station - half];
    let gearbox = car.driver.gearbox;
    *says.1 = engine_now(&car);
    *says.0 = Driven {
        rpm: gearbox.rpm,
        gear: gearbox.gear,
        in_change: gearbox.change.is_some(),
        throttle: car.controls.throttle,
        brake: car.controls.brake,
        drive: asked.wheels.iter().map(|wheel| wheel.drive).sum(),
        steer: steers[inner],
        steers,
        speed: velocity.linear.dot(transform.forward()),
        station: course.surveyed(place.station),
        axles: axles.map(|axle| course.surveyed(axle)),
        right: place.right,
        loads,
        travel,
        rolled: car.rolled,
    };
}
