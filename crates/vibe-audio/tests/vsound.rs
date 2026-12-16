//! REQ-AUDIO-011: an `AudioSource` that names a `.vsound` file plays a sound that the engine
//! computes on the thread of the sound device, through the same voice as a file, a little
//! different at each play.
//!
//! The tests play the jump and the pick-up of `assets/sounds/` through the offline output.
//! An ignored test writes them, each played three times, as WAV files to listen to:
//!
//! ```text
//! cargo test -p vibe-audio --test vsound -- --ignored --nocapture
//! ```
//!
//! The files go to `target/vsound/` of the workspace.

mod common;

use std::path::PathBuf;

use common::*;
use glam::Vec3;
use vibe_audio::{AudioGroup, AudioListener, AudioSource, AudioVolumes, SoundDescription};
use vibe_core::ecs::Entity;
use vibe_core::{App, GlobalTransform, Transform};

const JUMP: &str = "sounds/jump.vsound";
const PICKUP: &str = "sounds/pickup.vsound";
const JUMP_TEXT: &str = include_str!("../../../assets/sounds/jump.vsound");
const PICKUP_TEXT: &str = include_str!("../../../assets/sounds/pickup.vsound");

fn jump() -> SoundDescription {
    SoundDescription::parse(JUMP_TEXT).expect("the jump")
}

fn vsound_app() -> App {
    app(&[
        (JUMP, JUMP_TEXT.as_bytes().to_vec()),
        (PICKUP, PICKUP_TEXT.as_bytes().to_vec()),
        ("sounds/wrong.vsound", b"wave = 'circle'\n".to_vec()),
    ])
}

/// The samples of a channel from the first that is not 0: the mixer starts a sound at the
/// start of one of its spans, so the silence before it differs.
fn from_first_sound(frames: &[[f32; 2]], channel: usize) -> Vec<f32> {
    let first = frames.iter().position(|frame| frame[channel] != 0.0);
    let first = first.unwrap_or(frames.len());
    frames[first..].iter().map(|frame| frame[channel]).collect()
}

/// The samples of a description and a seed at the rate of the output, from the first that
/// is not 0.
fn expected(description: &SoundDescription, seed: u64) -> Vec<f32> {
    let samples = description.render(seed, RATE);
    let first = samples.iter().position(|sample| *sample != 0.0);
    samples[first.unwrap_or(samples.len())..].to_vec()
}

/// Whether `heard` begins with `samples` times `gain`, each within 1e-6.
fn plays(heard: &[f32], samples: &[f32], gain: f32) -> bool {
    heard.len() >= samples.len()
        && heard
            .iter()
            .zip(samples)
            .all(|(heard, sample)| near(*heard, sample * gain, 1e-6))
}

/// Plays the source of `entity` again and gives what is heard in the next `seconds`.
fn play_again(app: &mut App, entity: Entity, seconds: f32) -> Vec<[f32; 2]> {
    let world = app.world_mut();
    world
        .get_mut::<AudioSource>(entity)
        .expect("a source")
        .play();
    app.update();
    render(app, seconds)
}

/// Three plays of the jump, each from its first sound.
fn three_jumps(app: &mut App) -> Vec<Vec<f32>> {
    let source = AudioSource::new(JUMP).without_autoplay();
    let entity = spawn(app, source);
    app.update();
    (0..3)
        .map(|_| from_first_sound(&play_again(app, entity, 0.4), 0))
        .collect()
}

// REQ-AUDIO-011, criterion 2
#[test]
fn req_audio_011_a_vsound_plays_its_description_at_the_rate_of_the_output() {
    let mut app = vsound_app();
    let entity = spawn(&mut app, AudioSource::new(JUMP).with_seed(7));
    app.update();
    assert!(output(&app).is_playing(entity));

    let frames = render(&mut app, 0.5);
    app.update();

    let samples = expected(&jump(), 7);
    let left = from_first_sound(&frames, 0);
    assert!(plays(&left, &samples, 1.0), "the left channel");
    assert!(plays(&from_first_sound(&frames, 1), &samples, 1.0));
    assert!(left[samples.len()..].iter().all(|sample| *sample == 0.0));
    assert!(!output(&app).is_playing(entity), "it ended");
    assert_eq!(output(&app).voices(), 0);
}

// REQ-AUDIO-011, criterion 3
#[test]
fn req_audio_011_each_play_draws_a_new_seed_and_a_run_gives_the_same_sounds() {
    let first = three_jumps(&mut vsound_app());
    let again = three_jumps(&mut vsound_app());

    assert_eq!(first, again, "the same input gives the same sounds");
    assert_ne!(first[0], first[1]);
    assert_ne!(first[1], first[2]);
    assert_ne!(first[0], first[2]);
}

/// The mix of a loud and a quiet jump that start in the same frame.
fn two_jumps_at_once() -> Vec<[f32; 2]> {
    let mut app = vsound_app();
    spawn(&mut app, AudioSource::new(JUMP));
    spawn(&mut app, AudioSource::new(JUMP).with_volume(0.25));
    app.update();
    render(&mut app, 0.4)
}

// REQ-AUDIO-011, criterion 3
#[test]
fn req_audio_011_sounds_that_start_in_one_frame_draw_their_seeds_in_the_order_of_their_entities() {
    // Each app keeps the sounds that wait in a table of its own order: without an order of
    // their own, the two would get each other's seed in about half of the runs.
    let first = two_jumps_at_once();
    for run in 1..8 {
        assert!(two_jumps_at_once() == first, "run {run}");
    }
}

// REQ-AUDIO-011, criterion 3
#[test]
fn req_audio_011_a_source_with_a_seed_plays_the_same_at_each_play() {
    let mut app = vsound_app();
    let source = AudioSource::new(JUMP).with_seed(42).without_autoplay();
    let entity = spawn(&mut app, source);
    app.update();
    let samples = expected(&jump(), 42);
    for play in 0..3 {
        let heard = from_first_sound(&play_again(&mut app, entity, 0.4), 0);
        assert!(plays(&heard, &samples, 1.0), "play {play}");
    }
}

// REQ-AUDIO-011, criterion 4
#[test]
fn req_audio_011_the_volume_and_the_group_apply_as_to_a_file() {
    let mut app = vsound_app();
    app.world_mut().resource_mut::<AudioVolumes>().music = 0.5;
    let source = AudioSource::new(JUMP)
        .with_seed(3)
        .with_volume(0.5)
        .in_group(AudioGroup::Music);
    spawn(&mut app, source);
    app.update();
    let heard = from_first_sound(&render(&mut app, 0.5), 0);
    assert!(plays(&heard, &expected(&jump(), 3), 0.25));

    app.world_mut().resource_mut::<AudioVolumes>().effects = 0.0;
    spawn(&mut app, AudioSource::new(PICKUP));
    app.update();
    assert_eq!(heard_frames(&render(&mut app, 0.5)), 0);
}

// REQ-AUDIO-011, criterion 4
#[test]
fn req_audio_011_a_pitch_of_two_plays_in_half_the_time() {
    let mut app = vsound_app();
    spawn(
        &mut app,
        AudioSource::new(JUMP).with_seed(5).with_pitch(2.0),
    );
    app.update();
    let heard = heard_frames(&render(&mut app, 0.5)) as f32;
    let length = expected(&jump(), 5).len() as f32;
    assert!(near(heard, length / 2.0, 600.0), "{heard} of {length}");
}

// REQ-AUDIO-011, criterion 4
#[test]
fn req_audio_011_a_vsound_is_heard_from_its_place_in_the_world() {
    let mut app = vsound_app();
    let transform = Transform::default();
    let world = app.world_mut();
    world.spawn((
        AudioListener::default(),
        transform,
        GlobalTransform::from(transform),
    ));
    let source = AudioSource::new(JUMP).with_seed(9);
    spawn_at(&mut app, source, Vec3::new(4.0, 0.0, 0.0));
    app.update();

    let frames = render(&mut app, 0.5);

    // 4 m away: a quarter. All on the right: 1.41 there and 0 on the left.
    let right = from_first_sound(&frames, 1);
    assert!(plays(&right, &expected(&jump(), 9), 0.25 * 2f32.sqrt()));
    assert!(frames.iter().all(|frame| frame[0].abs() < 1e-6));
}

// REQ-AUDIO-011, criterion 4
#[test]
fn req_audio_011_a_looped_vsound_plays_on_with_new_seeds() {
    let mut app = vsound_app();
    let source = AudioSource::new(JUMP).with_seed(11).looping();
    let entity = spawn(&mut app, source);
    app.update();

    let frames = render(&mut app, 1.2);
    app.update();

    assert!(output(&app).is_playing(entity));
    let heard = from_first_sound(&frames, 0);
    let once = expected(&jump(), 11);
    assert!(plays(&heard, &once, 1.0));
    // More than four plays of about 0.25 s, and the second is not the first again.
    assert!(heard_frames(&frames) > 4 * once.len() * 9 / 10);
    assert_ne!(heard[once.len() + 1..2 * once.len()], once[1..]);
}

// REQ-AUDIO-011, criterion 4
#[test]
fn req_audio_011_a_vsound_pauses_resumes_and_stops_as_a_file() {
    let mut app = vsound_app();
    let source = AudioSource::new(JUMP).looping();
    let entity = spawn(&mut app, source);
    app.update();
    assert!(heard_frames(&render(&mut app, 0.05)) > 0);

    let ask = |app: &mut App, request: fn(&mut AudioSource)| {
        request(
            &mut app
                .world_mut()
                .get_mut::<AudioSource>(entity)
                .expect("a source"),
        );
        app.update();
        render(app, 0.01);
    };
    ask(&mut app, AudioSource::pause);
    assert!(!output(&app).is_playing(entity));
    assert_eq!(heard_frames(&render(&mut app, 0.1)), 0);

    ask(&mut app, AudioSource::resume);
    assert!(output(&app).is_playing(entity));
    assert!(heard_frames(&render(&mut app, 0.05)) > 0);

    ask(&mut app, AudioSource::stop);
    assert!(!output(&app).is_playing(entity));
    assert_eq!(output(&app).voices(), 0);
    assert_eq!(heard_frames(&render(&mut app, 0.1)), 0);
}

// REQ-AUDIO-011, criterion 4
#[test]
fn req_audio_011_streamed_is_ignored_for_a_vsound() {
    let mut app = vsound_app();
    spawn(&mut app, AudioSource::new(JUMP).with_seed(2).streaming());
    app.update();
    let heard = from_first_sound(&render(&mut app, 0.5), 0);
    assert!(plays(&heard, &expected(&jump(), 2), 1.0));
}

// REQ-AUDIO-011, criterion 1
#[test]
fn req_audio_011_a_vsound_that_is_wrong_or_missing_plays_nothing() {
    let mut app = vsound_app();
    let wrong = spawn(&mut app, AudioSource::new("sounds/wrong.vsound"));
    let missing = spawn(&mut app, AudioSource::new("sounds/missing.vsound"));
    app.update();
    for entity in [wrong, missing] {
        assert!(!output(&app).is_waiting(entity));
        assert!(!output(&app).is_playing(entity));
    }
    assert_eq!(heard_frames(&render(&mut app, 0.1)), 0);
}

fn out_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/vsound");
    std::fs::create_dir_all(&dir).expect("the folder of the sounds");
    dir.canonicalize().expect("the folder of the sounds")
}

/// The left channel of each play of `names` in turn, through one output, with a gap after
/// each: the seeds are those that the output draws.
fn played_in_turn(names: &[&str]) -> Vec<f32> {
    let mut app = vsound_app();
    let mut entities = std::collections::HashMap::new();
    for name in names {
        let source = AudioSource::new(*name).without_autoplay();
        entities
            .entry(*name)
            .or_insert_with(|| spawn(&mut app, source));
    }
    app.update();
    let mut all = Vec::new();
    for name in names {
        let frames = play_again(&mut app, entities[name], 0.5);
        all.extend(frames.iter().map(|frame| frame[0]));
    }
    all
}

#[test]
#[ignore = "writes WAV files to look at and listen to; run by hand"]
fn the_jump_and_the_pick_up_are_written_as_wav_files_through_the_output() {
    let files = [
        ("jump", vec![JUMP; 3]),
        ("pickup", vec![PICKUP; 3]),
        ("sequence", [JUMP, PICKUP].repeat(3)),
    ];
    for (name, names) in files {
        let samples = played_in_turn(&names);
        let peak = samples.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        assert!(peak < 0.891, "{name}: below -1 dBFS");
        assert_eq!(samples.last(), Some(&0.0), "{name}: ends at silence");
        let path = out_dir().join(format!("{name}.wav"));
        std::fs::write(&path, wav(RATE, &samples)).expect("the WAV file");
        println!(
            "{name}: {:.2} s, peak {:.1} dBFS, {}",
            samples.len() as f32 / RATE as f32,
            20.0 * peak.log10(),
            path.display()
        );
    }
}
