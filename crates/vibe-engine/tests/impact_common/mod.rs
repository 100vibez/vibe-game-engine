//! What the tests of impacts share (REQ-AUDIO-014): a world with the surfaces of the engine,
//! a floor with the stone surface, boxes that ask for impacts, the hits that the engine
//! released, and the samples of the offline output. The tests drive the fixed step and the
//! frames themselves, and no test needs a sound device.
#![allow(dead_code)]

use std::time::Duration;

use glam::Vec3;
use vibe_engine::audio::{AudioOutput, AudioOutputKind, AudioSettings};
use vibe_engine::core::{Clock, FixedTime};
use vibe_engine::ecs::EventReader;
use vibe_engine::physics::{Collider, ContactImpact, PhysicsConfig, RigidBodyType};
use vibe_engine::prelude::*;
use vibe_engine::{ImpactHit, ImpactHitVoice};

#[path = "../asset_files/mod.rs"]
mod asset_files;

pub use asset_files::{settle, Files};

pub const WOOD: &str = "surfaces/wood.vsurface";
pub const STONE: &str = "surfaces/stone.vsurface";
pub const WATER: &str = "surfaces/water.vsurface";
pub const MISSING: &str = "surfaces/missing.vsurface";
pub const WRONG: &str = "surfaces/wrong.vsurface";
pub const HUM: &str = "sounds/hum.wav";
pub const RATE: u32 = 48_000;
pub const GRAVITY: f32 = 9.81;

/// The hits that the engine released, each with the frame in which it was released.
#[derive(Default)]
pub struct Heard(pub Vec<(u64, ImpactHit)>);
resource!(Heard);

/// The frames run so far.
#[derive(Default)]
pub struct Frames(pub u64);
resource!(Frames);

fn hear(mut hits: EventReader<ImpactHit>, mut heard: ResMut<Heard>, mut frames: ResMut<Frames>) {
    frames.0 += 1;
    let frame = frames.0;
    heard.0.extend(hits.read().map(|hit| (frame, hit.clone())));
}

/// A world with the surfaces of the engine, an offline output with `voices` voices, steps of
/// `step`, and a listener at `ear` that looks along -z. The clock stands still until
/// [`run`] moves it.
pub fn world_with(step: Duration, voices: usize, ear: Vec3) -> App {
    app_of(&Files::default(), step, voices, ear)
}

/// The same with the files of a test, and the listener at the origin.
pub fn world_with_files(files: &Files, step: Duration, voices: usize) -> App {
    app_of(files, step, voices, Vec3::ZERO)
}

fn app_of(files: &Files, step: Duration, voices: usize, ear: Vec3) -> App {
    for (name, text) in [
        (
            WOOD,
            include_str!("../../../../assets/surfaces/wood.vsurface"),
        ),
        (
            STONE,
            include_str!("../../../../assets/surfaces/stone.vsurface"),
        ),
        (
            WATER,
            include_str!("../../../../assets/surfaces/water.vsurface"),
        ),
    ] {
        files.write(name, text.as_bytes().to_vec());
    }
    files.write(WRONG, b"not a surface".to_vec());
    let settings = AudioSettings {
        output: AudioOutputKind::Offline { sample_rate: RATE },
        max_voices: voices,
        ..AudioSettings::default()
    };
    let mut app = Game::new()
        .resource(files.reader())
        .resource(settings)
        .into_app();
    app.world_mut().resource_mut::<FixedTime>().set_step(step);
    app.world_mut()
        .resource_mut::<Clock>()
        .set_frame(Duration::ZERO);
    app.insert_resource(Heard::default());
    app.insert_resource(Frames::default());
    app.add_system_in(Phase::Derive, hear);
    let place = Transform::from_position(ear);
    app.world_mut().spawn((
        AudioListener::default(),
        place,
        GlobalTransform::from(place),
    ));
    app
}

/// A world with steps of 1/60 s, 32 voices and the listener 3 m from the middle.
pub fn world() -> App {
    world_with(
        Duration::from_secs_f64(1.0 / 60.0),
        32,
        Vec3::new(0.0, 0.5, 3.0),
    )
}

/// Turns gravity off.
pub fn without_gravity(app: &mut App) {
    app.world_mut().resource_mut::<PhysicsConfig>().gravity = Vec3::ZERO;
}

/// A static floor with its top at y = 0, of `surface`.
pub fn floor(app: &mut App, surface: Option<&str>) -> Entity {
    let collider = Collider::cuboid(50.0, 0.5, 50.0);
    let floor = app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        collider,
    ));
    if let Some(surface) = surface {
        app.world_mut().insert(floor, Surface::new(surface));
    }
    floor
}

/// A box of `side` metres and `mass` kg that asks for impacts, of `surface`, with its
/// bottom `height` metres over the floor at `x`.
pub fn falling_box(
    app: &mut App,
    surface: Option<&str>,
    (side, mass): (f32, f32),
    (x, height): (f32, f32),
) -> Entity {
    let entity = app.world_mut().spawn_empty();
    make_box(app, entity, surface, (side, mass), (x, height));
    entity
}

/// Makes `entity` the box of [`falling_box`].
pub fn make_box(
    app: &mut App,
    entity: Entity,
    surface: Option<&str>,
    (side, mass): (f32, f32),
    (x, height): (f32, f32),
) {
    let half = side / 2.0;
    let collider = Collider::cuboid(half, half, half)
        .with_density(mass / (side * side * side))
        .with_impact_events(0.5);
    let place = Transform::from_xyz(x, half + height, 0.0);
    let body = (place, RigidBodyType::Dynamic, collider);
    app.world_mut().insert(entity, body);
    if let Some(surface) = surface {
        app.world_mut().insert(entity, Surface::new(surface));
    }
}

/// Loads the surfaces of the entities, with the clock still.
pub fn load(app: &mut App) {
    settle(app);
    app.update();
}

/// The length of a step.
pub fn step_of(app: &App) -> Duration {
    app.world().resource::<FixedTime>().step()
}

/// Runs `frames` frames of `steps` steps each.
pub fn run_frames(app: &mut App, frames: u32, steps: u32) {
    let frame = step_of(app) * steps;
    app.world_mut().resource_mut::<Clock>().set_frame(frame);
    for _ in 0..frames {
        app.update();
    }
    app.world_mut()
        .resource_mut::<Clock>()
        .set_frame(Duration::ZERO);
}

/// Runs `count` frames of one step each.
pub fn run(app: &mut App, count: u32) {
    run_frames(app, count, 1);
}

/// The hits released so far.
pub fn hits(app: &App) -> Vec<ImpactHit> {
    let heard = &app.world().resource::<Heard>().0;
    heard.iter().map(|(_, hit)| hit.clone()).collect()
}

/// The voice of `entity` in a hit.
pub fn voice_of(hit: &ImpactHit, entity: Entity) -> Option<ImpactHitVoice> {
    hit.voices
        .iter()
        .copied()
        .find(|voice| voice.entity == entity)
}

/// Sends a contact of two entities, which the next step reads.
pub fn contact(app: &mut App, (a, b): (Entity, Entity), point: Vec3, impulse: f32) {
    app.world_mut().send_event(ContactImpact {
        entity_a: a,
        entity_b: b,
        point,
        normal: Vec3::Y,
        impulse,
        relative_speed: 1.0,
    });
}

/// Two boxes of wood of 0.4 m and 1 kg far over the floor, which no contact of the physics
/// reaches, for the contacts that a test sends itself.
pub fn two_boxes(app: &mut App) -> (Entity, Entity) {
    without_gravity(app);
    let a = falling_box(app, Some(WOOD), (0.4, 1.0), (-1.0, 50.0));
    let b = falling_box(app, Some(WOOD), (0.4, 1.0), (1.0, 50.0));
    load(app);
    (a, b)
}

/// The next `seconds` of the offline output.
pub fn render(app: &mut App, seconds: f32) -> Vec<[f32; 2]> {
    let frames = (RATE as f32 * seconds) as usize;
    let mut output = app.world_mut().resource_mut::<AudioOutput>();
    output.render(frames).unwrap_or_default()
}

/// The largest absolute sample of a channel.
pub fn peak(frames: &[[f32; 2]], channel: usize) -> f32 {
    frames
        .iter()
        .fold(0.0, |top, frame| top.max(frame[channel].abs()))
}

/// The index of the first frame that is not silent.
pub fn first_heard(frames: &[[f32; 2]]) -> Option<usize> {
    frames
        .iter()
        .position(|frame| frame[0].abs() > 1e-6 || frame[1].abs() > 1e-6)
}

/// The number of sounds that play.
pub fn voices(app: &App) -> usize {
    app.world().resource::<AudioOutput>().voices()
}

/// A WAV file of a constant level, 0.5 s, at the rate of the output.
pub fn hum() -> Vec<u8> {
    let samples = vec![0.25_f32; RATE as usize / 2];
    let mut bytes = Vec::new();
    let data = (samples.len() * 2) as u32;
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    for value in [16_u32, 1 | (1 << 16), RATE, RATE * 2, 2 | (16 << 16)] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&((sample * 32_767.0) as i16).to_le_bytes());
    }
    bytes
}

/// A wood box of 0.4 m and 1 kg dropped from `height` m onto a stone floor, until it lies.
pub fn landing(height: f32) -> (App, Entity, Entity) {
    landing_after(height, 0)
}

/// The same landing after `extra` empty entities, which give the hit other seeds.
pub fn landing_after(height: f32, extra: usize) -> (App, Entity, Entity) {
    let mut app = world();
    for _ in 0..extra {
        app.world_mut().spawn_empty();
    }
    let floor = floor(&mut app, Some(STONE));
    let wood = falling_box(&mut app, Some(WOOD), (0.4, 1.0), (0.0, height));
    load(&mut app);
    run(&mut app, 120);
    (app, floor, wood)
}

/// 50 wood boxes of 0.3 m and 1 kg that ask, in ten layers from 1 to 3 m over the floor.
pub fn pile(app: &mut App) {
    for index in 0..50 {
        let (column, layer) = ((index % 5) as f32, (index / 5) as f32);
        let x = (column - 2.0) * 0.35;
        let height = 1.0 + layer * 2.0 / 9.0;
        let entity = falling_box(app, Some(WOOD), (0.3, 1.0), (x, height));
        let z = (index % 3) as f32 * 0.1;
        let place = Transform::from_xyz(x, 0.15 + height, z);
        app.world_mut().insert(entity, place);
    }
}

/// Moves the listener to `to`; the next fixed step hears from there.
pub fn move_listener(app: &mut App, to: Vec3) {
    let world = app.world_mut();
    let mut listeners = world.query::<(Entity, &AudioListener)>();
    let listener: Vec<Entity> = listeners.iter(world).map(|(entity, _)| entity).collect();
    let place = Transform::from_position(to);
    world.insert(listener[0], (place, GlobalTransform::from(place)));
}

/// The index of the place of an entity in the world, as its text gives it: for tests that
/// need a place used again.
pub fn place_of(entity: Entity) -> String {
    let text = format!("{entity:?}");
    text.split('v').next().unwrap_or_default().to_owned()
}
