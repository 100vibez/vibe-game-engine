//! What the tests of footsteps share (REQ-AUDIO-025, REQ-AUDIO-026): a world with the shipped
//! surfaces, an offline output, a floor, a character of the controller with footsteps, the
//! steps that the engine took and the voices that the output started. The tests drive the
//! fixed step and the frames themselves, and no test needs a sound device.
#![allow(dead_code)]

use std::collections::HashSet;
use std::time::Duration;

use glam::Vec3;
use vibe_engine::audio::{AudioOutput, AudioOutputKind, AudioSettings, AudioSystems, StepSound};
use vibe_engine::core::{Clock, FixedTime};
use vibe_engine::ecs::EventReader;
use vibe_engine::physics::{
    CharacterController, CharacterMotion, CharacterState, Collider, RigidBodyType,
};
use vibe_engine::prelude::*;
use vibe_engine::{Footstep, Footsteps};

#[path = "../asset_files/mod.rs"]
mod asset_files;

pub use asset_files::{settle, Files};

pub const GRAVEL: &str = "surfaces/gravel.vsurface";
pub const SNOW: &str = "surfaces/snow.vsurface";
pub const GRASS: &str = "surfaces/grass.vsurface";
pub const WOOD: &str = "surfaces/wood.vsurface";
pub const STONE: &str = "surfaces/stone.vsurface";
pub const MISSING: &str = "surfaces/missing.vsurface";
pub const WRONG: &str = "surfaces/wrong.vsurface";
pub const HUM: &str = "sounds/hum.wav";
pub const RATE: u32 = 48_000;
/// The length of a fixed step.
pub const STEP: f32 = 1.0 / 60.0;
/// The radius and half the straight length of the capsule: the character is 1.8 m tall.
pub const RADIUS: f32 = 0.3;
pub const HALF_HEIGHT: f32 = 0.6;
/// The height of the centre of a character that stands on ground at height zero.
pub const STANDING: f32 = HALF_HEIGHT + RADIUS + 0.02;

/// The steps that the engine took, each with the frame in which it was said.
#[derive(Default)]
pub struct Taken(pub Vec<(u64, Footstep)>);
resource!(Taken);

/// The voices of steps that the output started, each with the frame in which it started.
#[derive(Default)]
pub struct Started(pub Vec<(u64, StepSound)>, HashSet<u64>);
resource!(Started);

/// The frames run so far.
#[derive(Default)]
pub struct Frames(pub u64);
resource!(Frames);

fn listen(
    mut said: EventReader<Footstep>,
    output: Res<AudioOutput>,
    (mut taken, mut started, mut frames): (ResMut<Taken>, ResMut<Started>, ResMut<Frames>),
) {
    frames.0 += 1;
    let frame = frames.0;
    taken.0.extend(said.read().map(|step| (frame, *step)));
    let started = &mut *started;
    for sound in output.steps() {
        if started.1.insert(sound.step.seed) {
            started.0.push((frame, sound.clone()));
        }
    }
}

/// Writes the shipped surfaces, a file that is not a surface and a hum.
fn write_files(files: &Files) {
    for (name, text) in [
        (
            GRAVEL,
            include_str!("../../../../assets/surfaces/gravel.vsurface"),
        ),
        (
            SNOW,
            include_str!("../../../../assets/surfaces/snow.vsurface"),
        ),
        (
            GRASS,
            include_str!("../../../../assets/surfaces/grass.vsurface"),
        ),
        (
            WOOD,
            include_str!("../../../../assets/surfaces/wood.vsurface"),
        ),
        (
            STONE,
            include_str!("../../../../assets/surfaces/stone.vsurface"),
        ),
    ] {
        files.write(name, text.as_bytes().to_vec());
    }
    files.write(WRONG, b"not a surface".to_vec());
    files.write(HUM, wav(&vec![0.25; RATE as usize / 2], 1));
}

/// A world with the shipped surfaces, an offline output with `voices` voices, fixed steps of
/// 1/60 s, and a listener at `ear` that looks along -z. The clock stands still until [`run`]
/// moves it.
pub fn world_with(voices: usize, ear: Vec3) -> App {
    world_of(&Files::default(), voices, ear)
}

/// The same with the files of a test.
pub fn world_of(files: &Files, voices: usize, ear: Vec3) -> App {
    write_files(files);
    let settings = AudioSettings {
        output: AudioOutputKind::Offline { sample_rate: RATE },
        max_voices: voices,
        ..AudioSettings::default()
    };
    let mut app = Game::new()
        .resource(files.reader())
        .resource(settings)
        .into_app();
    let step = Duration::from_secs_f32(STEP);
    app.world_mut().resource_mut::<FixedTime>().set_step(step);
    app.world_mut()
        .resource_mut::<Clock>()
        .set_frame(Duration::ZERO);
    app.insert_resource(Taken::default());
    app.insert_resource(Started::default());
    app.insert_resource(Frames::default());
    app.add_system_in(Phase::Derive, listen.after(AudioSystems));
    let place = Transform::from_position(ear);
    app.world_mut().spawn((
        AudioListener::default(),
        place,
        GlobalTransform::from(place),
    ));
    app
}

/// A world with 32 voices and the listener 1.6 m above the floor where the character starts.
pub fn world() -> App {
    world_with(32, Vec3::new(0.0, 1.6, 0.0))
}

/// A static floor with its top at height zero, from `from` to `to` along x, of `surface`.
pub fn floor_between(app: &mut App, (from, to): (f32, f32), surface: Option<&str>) -> Entity {
    let half = (to - from) / 2.0;
    let floor = app.world_mut().spawn((
        Transform::from_xyz(from + half, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(half, 0.5, 50.0),
    ));
    if let Some(surface) = surface {
        app.world_mut().insert(floor, Surface::new(surface));
    }
    floor
}

/// A static floor of 100 m with its top at height zero, of `surface`.
pub fn floor(app: &mut App, surface: Option<&str>) -> Entity {
    floor_between(app, (-50.0, 50.0), surface)
}

/// A character of the controller with footsteps, its centre at `at`.
pub fn character(app: &mut App, at: Vec3) -> Entity {
    app.world_mut().spawn((
        Transform::from_position(at),
        RigidBodyType::KinematicPositionBased,
        Collider::capsule(HALF_HEIGHT, RADIUS),
        CharacterController::default(),
        CharacterMotion::default(),
        Footsteps::default(),
    ))
}

/// A character that stands on the floor at `x`.
pub fn standing(app: &mut App, x: f32) -> Entity {
    character(app, Vec3::new(x, STANDING, 0.0))
}

/// Sets the velocity with which a character walks.
pub fn walk(app: &mut App, character: Entity, walk: Vec3) {
    let mut motion = app.world_mut().get_mut::<CharacterMotion>(character);
    motion.as_mut().expect("the character has a motion").walk = walk;
}

/// Asks a character to jump.
pub fn jump(app: &mut App, character: Entity) {
    let mut motion = app.world_mut().get_mut::<CharacterMotion>(character);
    motion.as_mut().expect("the character has a motion").jump = true;
}

/// Where a character is.
pub fn place(app: &App, character: Entity) -> Vec3 {
    let transform = app.world().get::<Transform>(character);
    transform.expect("the character has a transform").position
}

/// The state that the controller wrote.
pub fn state(app: &App, character: Entity) -> CharacterState {
    let state = app.world().get::<CharacterState>(character);
    *state.expect("the controller wrote a state")
}

/// Loads the surfaces of the entities, with the clock still.
pub fn load(app: &mut App) {
    settle(app);
    app.update();
}

/// Runs `frames` frames of `steps` fixed steps each.
pub fn run_frames(app: &mut App, frames: u32, steps: u32) {
    let frame = Duration::from_secs_f32(STEP) * steps;
    app.world_mut().resource_mut::<Clock>().set_frame(frame);
    for _ in 0..frames {
        app.update();
    }
    app.world_mut()
        .resource_mut::<Clock>()
        .set_frame(Duration::ZERO);
}

/// Runs `count` frames of one fixed step.
pub fn run(app: &mut App, count: u32) {
    run_frames(app, count, 1);
}

/// Runs frames of `steps` fixed steps until `done`, at most `frames` of them; fails if it is
/// not done by then.
pub fn run_until(app: &mut App, (frames, steps): (u32, u32), done: impl Fn(&App) -> bool) {
    for _ in 0..frames {
        if done(app) {
            return;
        }
        run_frames(app, 1, steps);
    }
    assert!(done(app), "not done after {frames} frames");
}

/// The steps taken so far.
pub fn taken(app: &App) -> Vec<Footstep> {
    let taken = &app.world().resource::<Taken>().0;
    taken.iter().map(|(_, step)| *step).collect()
}

/// The steps of `character` taken so far.
pub fn taken_by(app: &App, character: Entity) -> Vec<Footstep> {
    let all = taken(app);
    all.into_iter()
        .filter(|step| step.character == character)
        .collect()
}

/// Forgets the steps taken and the voices started so far.
pub fn forget(app: &mut App) {
    app.world_mut().resource_mut::<Taken>().0.clear();
    app.world_mut().resource_mut::<Started>().0.clear();
}

/// The voices of steps started so far, with their frames.
pub fn started(app: &App) -> Vec<(u64, StepSound)> {
    app.world().resource::<Started>().0.clone()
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

/// The root mean square of both channels.
pub fn rms(frames: &[[f32; 2]]) -> f32 {
    let sum: f64 = (frames.iter())
        .map(|[l, r]| f64::from(*l) * f64::from(*l) + f64::from(*r) * f64::from(*r))
        .sum();
    (sum / (2 * frames.len().max(1)) as f64).sqrt() as f32
}

/// The median of `values`.
pub fn median(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    values[values.len() / 2]
}

/// A WAV file of 16-bit samples at 48 kHz, of `channels` channels interleaved.
pub fn wav(samples: &[f32], channels: u16) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let block = u32::from(channels) * 2;
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36 + data).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    let format = 1 | (u32::from(channels) << 16);
    for value in [16_u32, format, RATE, RATE * block, block | (16 << 16)] {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&((sample.clamp(-1.0, 1.0) * 32_767.0) as i16).to_le_bytes());
    }
    bytes
}
