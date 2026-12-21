//! REQ-AUDIO-026, criteria 5 to 9: the cadence in the output, a landing from higher, the
//! limit on sounds, what repeats and a character of the 2D physics; and the ignored writer of
//! walks for listening.

use std::path::Path;

use glam::Vec3;
use vibe_engine::audio::{AudioOutput, StepDraw, STEP_PRIORITY};
use vibe_engine::prelude::*;

use crate::common::*;
use crate::heard::voice_samples;

/// The output of a walk: its frames, and where in them the frame in which each voice of a
/// step started begins.
struct Heard {
    frames: Vec<[f32; 2]>,
    starts: Vec<usize>,
}

/// Runs `frames` frames of `steps` fixed steps each and renders the output of each frame
/// after it.
fn heard(app: &mut App, frames: u32, steps: u32) -> Heard {
    let per_frame = (RATE / 60) as usize * steps as usize;
    let mut heard = Heard {
        frames: Vec::new(),
        starts: Vec::new(),
    };
    for _ in 0..frames {
        let before = started(app).len();
        run_frames(app, 1, steps);
        let rendered = app
            .world_mut()
            .resource_mut::<AudioOutput>()
            .render(per_frame);
        let at = heard.frames.len();
        heard
            .starts
            .extend((before..started(app).len()).map(|_| at));
        heard
            .frames
            .extend(rendered.unwrap_or_else(|| vec![[0.0; 2]; per_frame]));
    }
    heard
}

/// A character on gravel that starts at `x` and walks along x at `speed` m/s.
fn walking_on_gravel(x: f32, speed: f32) -> App {
    let mut app = world();
    floor(&mut app, Some(GRAVEL));
    let character = standing(&mut app, x);
    load(&mut app);
    walk(&mut app, character, Vec3::X * speed);
    app
}

/// Criterion 5: in 10 s on gravel 20 voices of steps start at 1.4 m/s and 40 at 2.8 m/s, and
/// the output is louder at 2.8 m/s. Each walk passes the listener half way.
#[test]
fn req_audio_026_the_output_follows_the_cadence() {
    let mut loudness = Vec::new();
    for (speed, voices) in [(1.4, 20), (2.8, 40)] {
        let mut app = walking_on_gravel(-5.0 * speed, speed);
        let heard = heard(&mut app, 600, 1);
        assert_eq!(started(&app).len(), voices, "{speed} m/s");
        loudness.push(rms(&heard.frames));
    }
    assert!(loudness[1] > loudness[0], "{loudness:?}");
}

/// The peak of the 0.4 s from the first sample of the first voice of a landing on gravel
/// from `height` metres, with `before` entities spawned before the character to change the
/// seeds of its steps.
fn landing_peak(height: f32, before: usize) -> f32 {
    let mut app = world();
    floor(&mut app, Some(GRAVEL));
    for _ in 0..before {
        app.world_mut().spawn_empty();
    }
    character(&mut app, Vec3::new(0.0, STANDING + height, 0.0));
    load(&mut app);
    run_until(&mut app, (300, 1), |app| !started(app).is_empty());
    let frames = render(&mut app, 0.4);
    peak(&frames, 0).max(peak(&frames, 1))
}

/// Criterion 6, as amended: the seed of the output cannot be set, so the seeds of the steps
/// are varied by 1 to 20 entities spawned before the character. The median peak of a landing
/// from 2 m is higher than that of a landing from 0.5 m.
#[test]
fn req_audio_026_a_landing_from_higher_is_louder() {
    let peaks = |height: f32| {
        (1..=20)
            .map(|before| landing_peak(height, before))
            .collect()
    };
    let (low, high): (Vec<f32>, Vec<f32>) = (peaks(0.5), peaks(2.0));
    assert!(low.iter().all(|peak| *peak > 0.0), "{low:?}");
    assert!(
        median(high.clone()) > median(low.clone()),
        "{low:?} {high:?}"
    );
}

/// Criterion 7: the voices of steps count in the limit with a priority of -1, below a source
/// of the default priority. With one voice and a looped source, no step starts; twenty walking
/// characters and a looped source never pass 8 voices, and the source keeps its voice.
#[test]
fn req_audio_026_steps_give_way_to_the_sounds_of_the_game() {
    assert_eq!(STEP_PRIORITY, -1);
    assert_eq!(AudioSource::new(HUM).priority, 0);
    for (max, walkers) in [(1, 1), (8, 20)] {
        let mut app = world_with(max, Vec3::new(0.0, 1.6, 0.0));
        floor(&mut app, Some(GRAVEL));
        let source = app
            .world_mut()
            .spawn(AudioSource::new(HUM).looping().not_spatial());
        let characters: Vec<Entity> = (0..walkers)
            .map(|k| character(&mut app, Vec3::new(-7.0, STANDING, k as f32 - 10.0)))
            .collect();
        load(&mut app);
        for character in &characters {
            walk(&mut app, *character, Vec3::X * 1.4);
        }
        for _ in 0..600 {
            run(&mut app, 1);
            let output = app.world().resource::<AudioOutput>();
            assert!(output.voices() <= max, "{max} voices");
            assert!(
                output.is_playing(source),
                "{max} voices: the source keeps its voice"
            );
        }
        assert_eq!(taken(&app).len(), 20 * walkers, "{max} voices");
        if max == 1 {
            assert!(started(&app).is_empty(), "no step starts");
        } else {
            assert!(!started(&app).is_empty(), "steps take the free voices");
        }
    }
}

/// Criterion 8: a slow walk at frames of 1/60 s and of 1/30 s gives the same voices of steps,
/// each from the frame that runs its fixed step, with the same samples from the first on.
#[test]
fn req_audio_026_the_voices_of_steps_do_not_depend_on_the_frames() {
    let mut runs = Vec::new();
    for steps in [1, 2] {
        // At 0.7 m/s a step comes each second, after the 0.6 s at most of the one before.
        let mut app = walking_on_gravel(-3.0, 0.7);
        let heard = heard(&mut app, 480 / steps, steps);
        let taken = &app.world().resource::<Taken>().0;
        for (frame, sound) in started(&app) {
            let step = taken
                .iter()
                .find(|(_, step)| StepDraw::of(step.seed).tuning == sound.step.seed);
            assert_eq!(
                step.map(|(at, _)| *at),
                Some(frame),
                "{steps} steps a frame"
            );
        }
        runs.push((started(&app), heard));
    }
    let ((sixty, at_60), (thirty, at_30)) = (&runs[0], &runs[1]);
    assert_eq!(sixty.len(), 8);
    assert_eq!(sixty.len(), thirty.len());
    for k in 0..sixty.len() {
        let sound = &sixty[k].1;
        assert_eq!(sound.step.seed, thirty[k].1.step.seed);
        let length = voice_samples(sound).len();
        for heard in [at_60, at_30] {
            let next = heard
                .starts
                .get(k + 1)
                .copied()
                .unwrap_or(heard.frames.len());
            assert!(
                heard.starts[k] + length <= next,
                "only steps, one at a time"
            );
        }
        let one = &at_60.frames[at_60.starts[k]..][..length];
        let other = &at_30.frames[at_30.starts[k]..][..length];
        assert_eq!(one, other, "voice {k}");
    }
}

/// Criterion 9: a character of the 2D physics on the shipped gravel starts one voice for
/// each step.
#[cfg(feature = "physics-2d")]
#[test]
fn req_audio_026_a_2d_character_is_heard_on_its_ground() {
    use glam::Vec2;
    use vibe_physics_2d::{CharacterController, CharacterMotion, Collider, RigidBodyType};

    let mut app = world();
    app.add_plugin(vibe_physics_2d::PhysicsPlugin);
    app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(50.0, 0.5),
        Surface::new(GRAVEL),
    ));
    let character = app.world_mut().spawn((
        Transform::from_xyz(-7.0, STANDING, 0.0),
        RigidBodyType::KinematicPositionBased,
        Collider::capsule(HALF_HEIGHT, RADIUS),
        CharacterController::default(),
        CharacterMotion::default(),
        vibe_engine::Footsteps::default(),
    ));
    load(&mut app);
    let mut motion = app.world_mut().get_mut::<CharacterMotion>(character);
    motion.as_mut().expect("a motion").walk = Vec2::X * 1.4;
    run(&mut app, 600);
    assert_eq!(taken_by(&app, character).len(), 20);
    assert_eq!(started(&app).len(), 20);
}

/// Writes, for listening, a walk of 10 s at 1.4 m/s and a landing from 1 m on each of the
/// four shipped steps to `target/footsteps/`.
#[test]
#[ignore = "writes WAV files for listening"]
fn req_audio_026_walks_are_written_as_wav_files() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/footsteps");
    std::fs::create_dir_all(&folder).expect("the folder of the files");
    for (name, surface) in [
        ("gravel", GRAVEL),
        ("snow", SNOW),
        ("grass", GRASS),
        ("wood", WOOD),
    ] {
        let mut app = world();
        floor(&mut app, Some(surface));
        let walker = standing(&mut app, -7.0);
        load(&mut app);
        walk(&mut app, walker, Vec3::X * 1.4);
        let walked = heard(&mut app, 600, 1).frames;

        let mut app = world();
        floor(&mut app, Some(surface));
        character(&mut app, Vec3::new(0.0, STANDING + 1.0, 0.0));
        load(&mut app);
        let landed = heard(&mut app, 120, 1).frames;

        for (kind, frames) in [("walk", walked), ("landing", landed)] {
            let samples: Vec<f32> = frames.iter().flatten().copied().collect();
            let file = folder.join(format!("{name}-{kind}.wav"));
            std::fs::write(&file, wav(&samples, 2)).expect("the file is written");
        }
    }
}

/// The output after the first voice of a slow walk on gravel starts: 0.6 s, then 0.5 s more,
/// with the character and its ground despawned when the voice starts if `despawn`, and
/// another entity suspended then.
fn after_the_first_step(despawn: bool) -> (Heard, Heard, App) {
    let mut app = world();
    let ground = floor(&mut app, Some(GRAVEL));
    let character = standing(&mut app, 0.0);
    load(&mut app);
    walk(&mut app, character, Vec3::X * 0.7);
    run_until(&mut app, (120, 1), |app| !started(app).is_empty());
    if despawn {
        app.world_mut().despawn(character);
        app.world_mut().despawn(ground);
    }
    let other = app.world_mut().spawn_empty();
    app.world_mut().set_active(other, false);
    let playing = heard(&mut app, 36, 1);
    let after = heard(&mut app, 30, 1);
    (playing, after, app)
}

/// A voice of a step has no entity: when its character and its ground are despawned while it
/// plays, and another entity is suspended, it plays on to its end with the same samples, and
/// is then forgotten.
#[test]
fn a_step_plays_on_when_its_character_is_despawned() {
    let (kept, ..) = after_the_first_step(false);
    let (despawned, after, app) = after_the_first_step(true);
    assert!(despawned
        .frames
        .iter()
        .flatten()
        .any(|sample| *sample != 0.0));
    assert_eq!(despawned.frames, kept.frames);
    let output = app.world().resource::<AudioOutput>();
    assert_eq!(output.steps().count(), 0);
    assert_eq!(output.voices(), 0);
    assert!(after.frames.iter().flatten().all(|sample| *sample == 0.0));
}
