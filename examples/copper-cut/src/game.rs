//! The program around the car: the road in the world, the keys, the reset and the numbers
//! on the screen.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use vibe_engine::assets::road::{Road, SweepOptions};
use vibe_engine::assets::{
    MeshInModel, MeshPart, Model, ModelMaterial, ModelNode, PictureSettings,
};
use vibe_engine::core::{FixedTime, PhysicsSystems};
use vibe_engine::ecs::{Commands, Entity, Query, Res, ResMut, SystemOrder};
use vibe_engine::physics::{
    ColliderShape, ModelShape, SurfaceKind, VehicleDrive, VehicleState, Velocity,
};
use vibe_engine::prelude::*;

use crate::autopilot::Autopilot;
use crate::driving::{Controls, Driver};
use crate::{car, chase, film, road, shown};

/// How far apart the rows of the picture of the plain road are, in metres.
const DRAWN_ROWS: f64 = 1.0;
/// Where the car stands at the start, in metres of the road.
const START: f64 = 2.5;
/// How far before where it is the car is put back on the road, in metres.
const BACK: f64 = 8.0;
/// The colours of the plain road: asphalt, gravel, stone, and what rises and falls
/// beside it.
const PLAIN: [[f32; 3]; 4] = [
    [0.16, 0.16, 0.17],
    [0.42, 0.38, 0.33],
    [0.5, 0.49, 0.46],
    [0.3, 0.33, 0.27],
];

/// Adds the road, the car and their systems to a game.
pub struct CopperCutPlugin;

impl Plugin for CopperCutPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Course {
            road: road::first_drive(),
        });
        app.insert_resource(Keys::default());
        app.insert_resource(Waited::default());
        app.insert_resource(chase::Chase::default());
        app.add_startup_system(make_road);
        app.add_system(place_car);
        app.add_system(read_keys);
        app.add_system_in(Phase::FixedStep, drive.before(PhysicsSystems::Dim3));
        app.add_system_in(Phase::FixedStep, find_on_road.after(PhysicsSystems::Dim3));
        app.add_system(shown::follow);
        app.add_system(chase::follow);
        app.add_system(show_numbers);
        film::set_up(app);
    }
}

/// The road of the drive.
pub struct Course {
    /// The road.
    pub road: Road,
}
resource!(Course);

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
}
resource!(Keys);

/// The frames that the program has waited for the ground before it puts the car on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Waited(u32);
resource!(Waited);

/// The car: its driver, and where it is on the road.
#[derive(Debug, Clone, Copy, Default)]
pub struct Car {
    /// The driver's side of the car.
    pub driver: Driver,
    /// The station of the car on the road.
    pub station: Option<f64>,
    /// How far it is to the right of the middle of the road, in metres.
    pub right: f64,
}
component!(Car);

/// The name of the model of a kind of ground.
fn ground_name(kind: u8) -> String {
    format!("made/road-ground-{kind}")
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

/// Makes the road: one plain model to draw, and one to collide with for each kind of
/// surface. The models are made here and not read from a file.
fn make_road(
    course: Res<Course>,
    mut names: ResMut<AssetNames>,
    mut holds: ResMut<AssetHolds>,
    mut models: ResMut<Assets<Model>>,
    mut commands: Commands,
) {
    let options = SweepOptions::new(DRAWN_ROWS, road::GROUND_ROWS);
    let swept = course.road.sweep_with(&road::section(), &options);
    let plain = |colour: &[f32; 3]| ModelMaterial {
        base_color: [colour[0], colour[1], colour[2], 1.0],
        metallic: 0.0,
        roughness: 0.9,
        ..ModelMaterial::default()
    };
    let drawn = |(material, mesh): (u8, vibe_engine::assets::road::DrawnMesh)| MeshPart {
        positions: mesh.positions,
        normals: Some(mesh.normals),
        uvs: Some(mesh.uvs),
        indices: Some(mesh.indices),
        material_index: Some(usize::from(material)),
    };
    let handle = holds.hold::<Model>(&mut names, "made/road");
    let parts = swept.drawn.into_iter().map(drawn).collect();
    models.insert_with_id(handle.id(), model(parts, PLAIN.iter().map(plain).collect()));
    commands.spawn((
        Name::new("Plain road"),
        Transform::default(),
        Mesh::asset("made/road"),
    ));
    for (kind, mesh) in swept.ground {
        let part = MeshPart {
            positions: mesh.positions,
            normals: None,
            uvs: None,
            indices: Some(mesh.indices.into_iter().flatten().collect()),
            material_index: None,
        };
        let name = ground_name(kind);
        let handle = holds.hold::<Model>(&mut names, &name);
        models.insert_with_id(handle.id(), model(vec![part], Vec::new()));
        let shape = ColliderShape::ModelTriMesh(ModelShape::file(name));
        commands.spawn((
            Transform::default(),
            Collider::new(shape),
            SurfaceKind(kind),
        ));
    }
}

/// Puts the car on the road once the ground is there, and back on it when asked.
fn place_car(
    colliders: Res<ModelColliders>,
    keys: Res<Keys>,
    mut cars: Query<(&mut Car, &mut Transform, &mut Velocity)>,
    mut waited: ResMut<Waited>,
    mut commands: Commands,
) {
    if let Some((mut car, mut transform, mut velocity)) = cars.iter_mut().next() {
        let back = if keys.back_to_start {
            Some(START)
        } else if keys.back_on_road {
            Some(car.station.unwrap_or(START) - BACK)
        } else {
            None
        };
        if let Some(station) = back {
            *car = Car::default();
            *transform = road::recovery(station);
            *velocity = Velocity::default();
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
        road::recovery(START),
        RigidBodyType::Dynamic,
        car::shell(),
        car::mass(),
        car::tune(),
        VehicleDrive::default(),
        Velocity::default(),
        Car::default(),
    ));
    shown::spawn(&mut commands);
}

/// Reads the keys.
fn read_keys(keyboard: Res<Keyboard>, mut keys: ResMut<Keys>, mut chase: ResMut<chase::Chase>) {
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
        chase.from_the_seat = !chase.from_the_seat;
    }
    keys.back_on_road = keyboard.just_pressed(KeyCode::R);
    keys.back_to_start = keyboard.just_pressed(KeyCode::Backspace);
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
        let driver = Autopilot {
            road: &course.road,
            end: road::FIRST_DRIVE,
        };
        let controls = match car.station {
            Some(station) if keys.autopilot => driver.controls(station, nose, speed),
            _ => keys.controls,
        };
        *asked = car
            .driver
            .step(controls, speed, state, time.step().as_secs_f32());
    }
}

/// Finds the car on the road after each step.
fn find_on_road(course: Res<Course>, mut cars: Query<(&mut Car, &Transform)>) {
    for (mut car, transform) in &mut cars {
        let near = car.station.map(|station| (station, 20.0));
        let place = course.road.place_of(transform.position.as_dvec3(), near);
        car.station = Some(place.station);
        car.right = place.right;
    }
}

/// Writes the numbers of the car on the screen.
fn show_numbers(
    keys: Res<Keys>,
    cars: Query<(&Car, &Transform, &Velocity)>,
    mut texts: Query<(Entity, &mut TextOnScreen)>,
    mut commands: Commands,
) {
    let Some((car, transform, velocity)) = cars.iter().next() else {
        return;
    };
    let speed = velocity.linear.dot(transform.forward());
    let text = format!(
        "{:3.0} km/h   {:.0} m{}",
        speed.abs() * 3.6,
        car.station.unwrap_or(0.0),
        if keys.autopilot { "   autopilot" } else { "" },
    );
    match texts.iter_mut().next() {
        Some((_, mut shown)) if shown.text != text => shown.text = text,
        Some(_) => {}
        None => {
            let shown = TextOnScreen::new(text)
                .with_look(TextLook::new(26.0))
                .at(ScreenPlace::TopLeft, [16.0, 16.0]);
            commands.spawn((Name::new("Numbers"), shown));
        }
    }
}
