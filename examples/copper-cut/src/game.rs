//! The program around the car: the road in the world, the keys, the reset, and what the
//! car does for those that show it and let it be heard.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use std::collections::BTreeMap;
use std::f32::consts::TAU;

use vibe_engine::assets::road::DrawnMesh;
use vibe_engine::assets::{
    MeshInModel, MeshPart, Model, ModelMaterial, ModelNode, PictureSettings,
};
use vibe_engine::core::{FixedTime, PhysicsSystems};
use vibe_engine::ecs::{Commands, Query, Res, ResMut, SystemOrder};
use vibe_engine::physics::{
    ColliderShape, ModelShape, SurfaceKind, VehicleDrive, VehicleState, Velocity,
};
use vibe_engine::prelude::*;

use crate::autopilot::Autopilot;
use crate::chase::{Chase, CHECKS};
use crate::driving::{Controls, Driver};
use crate::gearbox::Gear;
use crate::road::Course;
use crate::{car, chase, film, flow, pace, road, screen, shown, world};

/// How far before where it is the car is put back on the road, in metres.
const BACK: f64 = 8.0;
/// How far under the road the car is when it is put back by itself, in metres.
const FALLEN: f64 = 7.0;
/// The colours of the plain road: asphalt, gravel, stone, what rises and falls beside it,
/// the paint of an edge line and the grass of a verge.
const PLAIN: [[f32; 3]; 6] = [
    [0.05, 0.05, 0.055],
    [0.42, 0.38, 0.33],
    [0.5, 0.49, 0.46],
    [0.3, 0.33, 0.27],
    [0.8, 0.8, 0.78],
    [0.1, 0.17, 0.05],
];

/// Adds the road, the car and their systems to a game.
pub struct CopperCutPlugin;

impl Plugin for CopperCutPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Course::first_drive());
        app.insert_resource(Keys::default());
        app.insert_resource(Waited::default());
        app.insert_resource(Chase::default());
        app.insert_resource(Driven::default());
        app.insert_resource(EngineNow::default());
        let plain = shown::dress(app);
        app.insert_resource(plain);
        app.add_startup_system(make_road);
        app.add_system(place_car);
        app.add_system(read_keys);
        if !film::is_asked() && !pace::is_asked() {
            flow::set_up(app);
        }
        app.add_system_in(Phase::FixedStep, drive.before(PhysicsSystems::Dim3));
        app.add_system_in(Phase::FixedStep, read_car.after(PhysicsSystems::Dim3));
        app.add_system(shown::follow);
        app.add_system(chase::follow);
        screen::set_up(app);
        film::set_up(app);
        pace::set_up(app);
    }
}

/// What the keys ask for.
#[derive(Debug, Clone, Copy, Default)]
pub struct Keys {
    /// The controls of the car.
    pub controls: Controls,
    /// Whether the driver that follows the right lane drives.
    pub autopilot: bool,
    /// Whether the car is put back on the road in this frame, a little before where it is.
    pub back_on_road: bool,
    /// Whether the car goes back to the start in this frame.
    pub back_to_start: bool,
    /// The fixed eye of the design that is asked for in this frame: the car is put at its
    /// station, and the camera where the sheet has it.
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

/// A model of one mesh.
fn model(parts: Vec<MeshPart>, materials: Vec<ModelMaterial>) -> Model {
    Model {
        nodes: vec![ModelNode::of_mesh(0, Mat4::IDENTITY.to_cols_array_2d())],
        clips: Vec::new(),
        meshes: vec![MeshInModel { name: None, parts }],
        materials,
        textures: Vec::new(),
        picture_settings: PictureSettings::default(),
        emissive_luminance: 1.0,
    }
}

/// The model of a plain stretch of road.
fn plain(drawn: BTreeMap<u8, DrawnMesh>) -> Model {
    let colour = |colour: &[f32; 3]| ModelMaterial {
        base_color: [colour[0], colour[1], colour[2], 1.0],
        metallic: 0.0,
        roughness: 0.9,
        ..ModelMaterial::default()
    };
    let part = |(material, mesh): (u8, DrawnMesh)| MeshPart {
        positions: mesh.positions,
        normals: Some(mesh.normals),
        uvs: Some(mesh.uvs),
        indices: Some(mesh.indices),
        material_index: Some(usize::from(material)),
    };
    let parts = drawn.into_iter().map(part).collect();
    model(parts, PLAIN.iter().map(colour).collect())
}

/// Makes the road: what the car stands on, as models that are made here, and its plain
/// picture.
fn make_road(
    course: Res<Course>,
    is_plain: Res<Plain>,
    mut names: ResMut<AssetNames>,
    mut holds: ResMut<AssetHolds>,
    mut models: ResMut<Assets<Model>>,
    mut commands: Commands,
) {
    let made = world::made(&course);
    let mut draw = |name: &str, drawn: BTreeMap<u8, DrawnMesh>| {
        let handle = holds.hold::<Model>(&mut names, name);
        models.insert_with_id(handle.id(), plain(drawn));
        commands.spawn((
            Name::new("Plain road"),
            Transform::default(),
            Mesh::asset(name),
        ));
    };
    draw("made/road-after", made.after);
    if is_plain.road {
        draw("made/road-first", made.first);
    }
    for (number, piece) in made.ground.into_iter().enumerate() {
        let part = MeshPart {
            positions: piece.positions,
            normals: None,
            uvs: None,
            indices: Some(piece.indices),
            material_index: None,
        };
        let name = format!("made/ground-{number}");
        let handle = holds.hold::<Model>(&mut names, &name);
        models.insert_with_id(handle.id(), model(vec![part], Vec::new()));
        let shape = ColliderShape::ModelTriMesh(ModelShape::file(name));
        commands.spawn((
            Transform::default(),
            Collider::new(shape),
            SurfaceKind(piece.kind),
        ));
    }
}

/// Where the car is put in this frame, if it is put anywhere.
fn put_back(keys: &Keys, course: &Course, car: &Car, place: Vec3) -> Option<Transform> {
    if let Some(check) = keys.check.and_then(|check| CHECKS.get(check)) {
        return Some(chase::stands(check));
    }
    if keys.back_to_start {
        return Some(road::recovery(road::START));
    }
    let station = car.station?;
    let fallen = course
        .road
        .place_of(place.as_dvec3(), Some((station, 20.0)));
    let before = course.surveyed(station) - BACK;
    (keys.back_on_road || fallen.height < -FALLEN).then(|| road::recovery(before))
}

/// Puts the car on the road once the ground is there, and back on it when asked, or when
/// it has fallen off the mountain.
fn place_car(
    colliders: Res<ModelColliders>,
    keys: Res<Keys>,
    course: Res<Course>,
    is_plain: Res<Plain>,
    mut cars: Query<(&mut Car, &mut Transform, &mut Velocity)>,
    mut state: (ResMut<Waited>, ResMut<Chase>),
    mut commands: Commands,
) {
    let (waited, chase) = (&mut state.0, &mut state.1);
    if let Some((mut car, mut transform, mut velocity)) = cars.iter_mut().next() {
        if let Some(pose) = put_back(&keys, &course, &car, transform.position) {
            *car = Car::default();
            *transform = pose;
            *velocity = Velocity::default();
            chase.seed();
        }
        if let Some(check) = keys.check.and_then(|check| CHECKS.get(check)) {
            chase.fixed = Some(check.eye());
            chase.from_the_seat = check.from_the_seat;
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
        road::recovery(road::START),
        RigidBodyType::Dynamic,
        car::shell(),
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

/// Reads the keys.
pub(crate) fn read_keys(
    keyboard: Res<Keyboard>,
    mut keys: ResMut<Keys>,
    mut chase: ResMut<Chase>,
    mut block: ResMut<screen::Block>,
) {
    let held = |a: KeyCode, b: KeyCode| keyboard.pressed(a) || keyboard.pressed(b);
    let axis = |plus: bool, minus: bool| f32::from(u8::from(plus)) - f32::from(u8::from(minus));
    let left = held(KeyCode::ArrowLeft, KeyCode::A);
    let right = held(KeyCode::ArrowRight, KeyCode::D);
    keys.controls = Controls {
        steer: axis(left, right),
        throttle: axis(held(KeyCode::ArrowUp, KeyCode::W), false),
        brake: axis(held(KeyCode::ArrowDown, KeyCode::S), false),
    };
    if keyboard.just_pressed(KeyCode::P) {
        keys.autopilot = !keys.autopilot;
    }
    if keyboard.just_pressed(KeyCode::C) {
        // From a fixed eye back to the view that was chosen; else to the other view.
        if chase.fixed.take().is_none() {
            chase.from_the_seat = !chase.from_the_seat;
        }
        chase.seed();
    }
    if keyboard.just_pressed(KeyCode::H) {
        block.speed = !block.speed;
    }
    if keyboard.just_pressed(KeyCode::N) {
        block.numbers = !block.numbers;
    }
    keys.back_on_road = keyboard.just_pressed(KeyCode::R);
    keys.back_to_start = keyboard.just_pressed(KeyCode::Backspace);
    let digits = [KeyCode::Digit1, KeyCode::Digit2, KeyCode::Digit3];
    keys.check = digits.iter().position(|key| keyboard.just_pressed(*key));
}

/// Asks the wheels of the car for what its driver wants, before each step.
fn drive(
    course: Res<Course>,
    keys: Res<Keys>,
    time: Res<FixedTime>,
    mut cars: Query<(
        &mut Car,
        &Transform,
        &Velocity,
        Option<&VehicleState>,
        &mut VehicleDrive,
    )>,
) {
    for (mut car, transform, velocity, state, mut asked) in &mut cars {
        let forward = transform.forward();
        let speed = velocity.linear.dot(forward);
        let nose = (transform.position.as_dvec3(), forward.as_dvec3());
        let driver = Autopilot::proof_run(&course);
        let controls = match car.station {
            Some(station) if keys.autopilot => driver.controls(station, nose, speed),
            _ => keys.controls,
        };
        car.controls = controls;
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
fn read_car(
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
