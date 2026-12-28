//! The program around the kart: the track in the world, the keys, the laps and the numbers
//! on the screen.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

use glam::{DVec3, Mat3};
use vibe_engine::assets::road::{Gates, Passed, Progress, Road, SweepOptions};
use vibe_engine::assets::{
    MeshInModel, MeshPart, Model, ModelMaterial, ModelNode, ModelTexture, PictureSettings,
};
use vibe_engine::core::{FixedTime, PhysicsSystems};
use vibe_engine::ecs::{Commands, Entity, Query, Res, ResMut, SystemOrder};
use vibe_engine::physics::{
    ColliderShape, ModelShape, SurfaceKind, VehicleDrive, VehicleState, Velocity,
};
use vibe_engine::prelude::*;

use crate::autopilot::Autopilot;
use crate::chase;
use crate::driver::{Driver, Seen};
use crate::driving::Controls;
use crate::{dress, film, kart, shown, track};

/// How far apart the rows of the picture of the track are, in metres.
const DRAWN_ROWS: f64 = 1.0;
/// How far behind the start line the kart stands, in metres.
const GRID: f64 = 3.0;
/// The greys of the deck, of the strip beside it and of the rail.
const GREYS: [f32; 3] = [0.42, 0.3, 0.62];

/// Adds the track, the kart and their systems to a game.
pub struct KartTrackPlugin;

impl Plugin for KartTrackPlugin {
    fn build(&self, app: &mut App) {
        let road = track::road();
        let course = Course {
            gates: track::gates(&road),
            start: track::start_line(&road),
            road,
        };
        // The track in the colours of its kit where the kit is there, grey otherwise, and
        // the rails that the kit names beside it.
        let mut dressed = dress::asked();
        dressed.1 = dress::rails::asked(app, dressed.0.as_ref(), &course.road);
        if dressed.0.is_some() {
            dressed.2 = dress::start::asked(app, &course.road);
        }
        app.insert_resource(dressed);
        app.insert_resource(course);
        app.insert_resource(Keys::default());
        app.insert_resource(Grid::default());
        app.insert_resource(chase::Chase::default());
        app.add_startup_system(make_track);
        app.add_system(place_kart);
        app.add_system(read_keys);
        app.add_system_in(Phase::FixedStep, drive.before(PhysicsSystems::Dim3));
        app.add_system_in(Phase::FixedStep, count_laps.after(PhysicsSystems::Dim3));
        // The kart of a kit where the environment names one, the grey box otherwise.
        let kit = shown::place_kit(app);
        if let Err(why) = &kit {
            if !matches!(why, shown::NoKit::NotAsked) {
                log::warn!("no kit, the kart is the grey box: {why:?}");
            }
        }
        app.insert_resource(shown::Grey(kit.is_err()));
        app.add_system(shown::follow);
        app.add_system(chase::follow);
        app.add_system(show_numbers);
        film::set_up(app);
    }
}

/// The road of the track and its gates.
pub struct Course {
    /// The road.
    pub road: Road,
    /// The gates of a lap.
    pub gates: Gates,
    /// The line across the start, as a gate of its own.
    pub start: Gates,
}
resource!(Course);

/// What the keys ask for.
#[derive(Debug, Clone, Copy, Default)]
pub struct Keys {
    /// The controls of the kart.
    pub controls: Controls,
    /// Whether the driver that follows the middle of the track drives.
    pub autopilot: bool,
    /// Whether that driver drifts in the two bends that the drift is judged in.
    pub drifts: bool,
    /// Whether the kart goes back to the start in this frame.
    pub back_to_start: bool,
}
resource!(Keys);

/// The frames that the program has waited for the ground before it puts the kart on it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Grid(u32);
resource!(Grid);

/// The kart: its driver, and its laps.
#[derive(Debug, Clone, Copy, Default)]
pub struct Kart {
    /// The driver's side of the kart.
    pub driver: Driver,
    /// The station of the kart on the road.
    pub station: Option<f64>,
    /// Its gates and laps.
    pub lap: Progress,
    /// Its passes of the start line.
    pub start: Progress,
    /// The seconds of the lap that runs. `None` before the first pass of the start line.
    pub clock: Option<f32>,
    /// The seconds of the lap that was done last.
    pub last_lap: Option<f32>,
    /// The seconds in each of the stretches that are timed, in this lap or the last.
    pub timed: [Option<f32>; 2],
}
component!(Kart);

/// The name of the model of a kind of ground.
fn ground_name(kind: u8) -> String {
    format!("made/track-ground-{kind}")
}

/// The grey track: its cut, and a grey for each of its materials.
fn grey() -> dress::Plan {
    let grey = |grey: &f32| ModelMaterial {
        base_color: [*grey, *grey, *grey, 1.0],
        metallic: 0.0,
        roughness: 0.9,
        ..ModelMaterial::default()
    };
    dress::Plan {
        section: track::section(),
        options: SweepOptions::new(DRAWN_ROWS, track::GROUND_ROWS),
        picture_lanes: None,
        materials: GREYS.iter().map(grey).collect(),
        textures: Vec::new(),
    }
}

/// A model of one mesh whose parts have a material each.
fn model(
    parts: Vec<MeshPart>,
    materials: Vec<ModelMaterial>,
    textures: Vec<ModelTexture>,
) -> Model {
    Model {
        nodes: vec![ModelNode::of_mesh(0, Mat4::IDENTITY.to_cols_array_2d())],
        clips: Vec::new(),
        meshes: vec![MeshInModel { name: None, parts }],
        materials,
        textures,
        picture_settings: PictureSettings::default(),
        emissive_luminance: 1.0,
    }
}

/// Makes the track from its road: one model to draw, and one to collide with for each
/// kind of surface. The models are made here and not read from a file.
fn make_track(
    course: Res<Course>,
    dressed: Res<dress::Dressed>,
    mut names: ResMut<AssetNames>,
    mut holds: ResMut<AssetHolds>,
    mut models: ResMut<Assets<Model>>,
    mut commands: Commands,
) {
    let road = &course.road;
    let plan = match &dressed.0 {
        Some(deck) => deck.plan(road, dressed.1.as_ref()),
        None => grey(),
    };
    let mut swept = road.sweep_with(&plan.section, &plan.options);
    let mut drawn_with = plan.options;
    if let Some(lanes) = plan.picture_lanes {
        // A small machine draws wider lanes. The ground keeps its own: a lap is driven on
        // the same triangles on every machine.
        drawn_with = plan.options.with_lanes(lanes);
        swept.drawn = road.sweep_with(&plan.section, &drawn_with).drawn;
    }
    let drawn = |(material, mesh): (u8, vibe_engine::assets::road::DrawnMesh)| MeshPart {
        positions: mesh.positions,
        normals: Some(mesh.normals),
        uvs: Some(mesh.uvs),
        indices: Some(mesh.indices),
        material_index: Some(usize::from(material)),
    };
    let handle = holds.hold::<Model>(&mut names, "made/track");
    models.insert_with_id(
        handle.id(),
        model(
            swept.drawn.into_iter().map(drawn).collect(),
            plan.materials,
            plan.textures,
        ),
    );
    commands.spawn((
        Name::new("Track"),
        Transform::default(),
        Mesh::asset("made/track"),
    ));
    if let Some(start) = &dressed.2 {
        // The marks of the grid lie on what this machine draws of the deck.
        let laid = start.laid(road, &drawn_with);
        let (colour, normal) = &start.pictures;
        let (material, textures) = dress::material(colour, normal.as_deref());
        let handle = holds.hold::<Model>(&mut names, "made/grid");
        models.insert_with_id(
            handle.id(),
            model(vec![drawn((0, laid))], vec![material], textures),
        );
        commands.spawn((
            Name::new("Grid"),
            Transform::default(),
            Mesh::asset("made/grid"),
        ));
    }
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
        models.insert_with_id(handle.id(), model(vec![part], Vec::new(), Vec::new()));
        let shape = ColliderShape::ModelTriMesh(ModelShape::file(name));
        commands.spawn((
            Transform::default(),
            Collider::new(shape),
            SurfaceKind(kind),
        ));
    }
}

/// Where the kart stands before a lap: behind the start line, on the middle of the road.
fn grid(road: &Road) -> Transform {
    let frame = road.frame(-GRID);
    let narrow = |vector: DVec3| vector.as_vec3();
    let axes = Mat3::from_cols(
        narrow(frame.right),
        narrow(frame.up),
        -narrow(frame.forward),
    );
    Transform::from_position(narrow(frame.centre)).with_rotation(Quat::from_mat3(&axes))
}

/// Puts the kart on the grid once the ground is there, and back on it when asked.
fn place_kart(
    course: Res<Course>,
    colliders: Res<ModelColliders>,
    keys: Res<Keys>,
    grey: Res<shown::Grey>,
    mut karts: Query<(&mut Kart, &mut Transform, &mut Velocity)>,
    mut waited: ResMut<Grid>,
    mut commands: Commands,
) {
    if let Some((mut kart, mut transform, mut velocity)) = karts.iter_mut().next() {
        if keys.back_to_start {
            *kart = Kart::default();
            *transform = grid(&course.road);
            *velocity = Velocity::default();
        }
        return;
    }
    // The ground is cooked on a thread. A kart that is there before it falls through.
    waited.0 += 1;
    if waited.0 < 5 || !colliders.is_idle() {
        return;
    }
    commands.spawn((
        Name::new("Kart"),
        grid(&course.road),
        RigidBodyType::Dynamic,
        kart::shell(),
        kart::mass(),
        kart::tune(),
        VehicleDrive::default(),
        Velocity::default(),
        Kart::default(),
    ));
    if grey.0 {
        shown::spawn(&mut commands);
    }
}

/// Reads the keys.
fn read_keys(keyboard: Res<Keyboard>, mut keys: ResMut<Keys>) {
    let held = |a: KeyCode, b: KeyCode| keyboard.pressed(a) || keyboard.pressed(b);
    let axis = |plus: bool, minus: bool| f32::from(u8::from(plus)) - f32::from(u8::from(minus));
    let left = held(KeyCode::ArrowLeft, KeyCode::A);
    let right = held(KeyCode::ArrowRight, KeyCode::D);
    keys.controls = Controls {
        steer: axis(left, right),
        throttle: axis(held(KeyCode::ArrowUp, KeyCode::W), false),
        brake: axis(held(KeyCode::ArrowDown, KeyCode::S), false),
        drift: keyboard.pressed(KeyCode::Space),
    };
    if keyboard.just_pressed(KeyCode::P) {
        keys.autopilot = !keys.autopilot;
    }
    if keyboard.just_pressed(KeyCode::O) {
        keys.drifts = !keys.drifts;
    }
    keys.back_to_start = keyboard.just_pressed(KeyCode::R);
}

/// Asks the wheels of the kart for what its driver wants, before each step.
fn drive(
    course: Res<Course>,
    keys: Res<Keys>,
    time: Res<FixedTime>,
    mut karts: Query<(
        &mut Kart,
        &Transform,
        &Velocity,
        Option<&VehicleState>,
        &mut VehicleDrive,
    )>,
) {
    for (mut kart, transform, velocity, state, mut asked) in &mut karts {
        let forward = transform.forward();
        let speed = velocity.linear.dot(forward);
        let seen = Seen { speed, state };
        let nose = (transform.position.as_dvec3(), forward.as_dvec3());
        let driver = Autopilot {
            road: &course.road,
            drifts: if keys.drifts {
                &track::DRIFT_BENDS
            } else {
                &[]
            },
        };
        let controls = match kart.station {
            Some(station) if keys.autopilot => {
                driver.controls(station, nose, speed, kart.driver.drift)
            }
            _ => keys.controls,
        };
        *asked = kart
            .driver
            .step(controls, !keys.autopilot, seen, time.step().as_secs_f32());
    }
}

/// Finds the kart on the road after each step, and counts its gates and its laps.
fn count_laps(
    course: Res<Course>,
    time: Res<FixedTime>,
    mut karts: Query<(&mut Kart, &Transform)>,
) {
    for (mut kart, transform) in &mut karts {
        let before = kart.station;
        let near = before.map(|station| (station, 20.0));
        let place = course.road.place_of(transform.position.as_dvec3(), near);
        kart.station = Some(place.station);
        let half = course.road.width_at(place.station) * 0.5 + 0.6;
        let inside = place.right.abs() <= half && (-1.0..=5.0).contains(&place.height);
        let kart = &mut *kart;
        if let Some(clock) = &mut kart.clock {
            *clock += time.step().as_secs_f32();
        }
        for (timed, (from, to)) in kart.timed.iter_mut().zip(track::TIMED) {
            let was_before = before.is_some_and(|before| before < from);
            if was_before && place.station >= from {
                *timed = Some(0.0);
            } else if let (Some(timed), true) = (timed.as_mut(), place.station < to) {
                *timed += time.step().as_secs_f32();
            }
        }
        if course
            .start
            .step(&mut kart.start, place.station, inside, 5.0)
            != Passed::Nothing
            && kart.clock.is_none()
        {
            kart.clock = Some(0.0);
        }
        if let Passed::Lap(_) = course.gates.step(&mut kart.lap, place.station, inside, 5.0) {
            kart.last_lap = kart.clock.replace(0.0);
        }
    }
}

/// Writes the numbers of the kart on the screen.
fn show_numbers(
    keys: Res<Keys>,
    karts: Query<(&Kart, &Transform, &Velocity, Option<&VehicleState>)>,
    mut texts: Query<(Entity, &mut TextOnScreen)>,
    mut commands: Commands,
) {
    let Some((kart, transform, velocity, state)) = karts.iter().next() else {
        return;
    };
    let text = numbers(kart, transform, velocity, state, keys.autopilot);
    match texts.iter_mut().next() {
        Some((_, mut shown)) if shown.text != text => shown.text = text,
        Some(_) => {}
        None => {
            let shown = TextOnScreen::new(text)
                .with_look(TextLook::new(22.0))
                .at(ScreenPlace::TopLeft, [16.0, 16.0]);
            commands.spawn((Name::new("Numbers"), shown));
        }
    }
}

/// The numbers of the kart as lines of text.
fn numbers(
    kart: &Kart,
    transform: &Transform,
    velocity: &Velocity,
    state: Option<&VehicleState>,
    autopilot: bool,
) -> String {
    let speed = velocity.linear.dot(transform.forward());
    let aside = velocity.linear.dot(transform.right());
    // The angle between the nose that is shown and the way of the kart: what the body
    // slides by itself, and what the drift shows.
    let slip = if speed.abs() > 1.0 {
        aside.atan2(speed).to_degrees() + kart.driver.shown_slip.to_degrees()
    } else {
        0.0
    };
    let time = |seconds: Option<f32>| seconds.map_or("--".to_owned(), |s| format!("{s:.2} s"));
    let used = |wheels: std::ops::Range<usize>| {
        let wheels = state.and_then(|state| state.wheels.get(wheels));
        let used = wheels.map_or(0.0, |wheels| {
            wheels.iter().map(|wheel| wheel.grip_used).sum::<f32>() / 2.0
        });
        (used * 100.0).round()
    };
    let mode = match (autopilot, kart.driver.drift != 0.0) {
        (true, true) => "autopilot  DRIFT",
        (true, false) => "autopilot",
        (false, true) => "DRIFT",
        (false, false) => "",
    };
    let [tight, wide] = kart.timed.map(time);
    format!(
        "{speed:5.1} m/s  {:3.0} km/h  {mode}\nlap {}   last {}   station {:.0} m\nsteering {:+.2}   body slip {slip:+5.1} deg\ngrip in use: front {}%  rear {}%\nbend 195-265: {tight}   bend 340-430: {wide}",
        speed * 3.6,
        time(kart.clock),
        time(kart.last_lap),
        kart.station.unwrap_or(0.0),
        kart.driver.steer,
        used(0..2),
        used(2..4),
    )
}
