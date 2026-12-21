//! REQ-AUDIO-026, criteria 1 to 4: the ground chooses the steps, each step sounds the ground
//! of its fixed step, it is heard from the character, and it starts at its delay in the frame
//! of its fixed step.

use glam::Vec3;
use vibe_engine::audio::{StepDraw, StepSound, SurfaceSounds};
use vibe_engine::prelude::*;

use crate::common::*;

/// The steps of a shipped surface file.
fn steps_of(text: &str) -> vibe_engine::audio::synth::StepsDescription {
    let surface = SurfaceSounds::parse(text).expect("a surface");
    surface.steps.expect("steps")
}

/// The samples of the voice of a step at 48 kHz: the silence of its delay, then the step.
pub fn voice_samples(sound: &StepSound) -> Vec<f32> {
    let silent = (sound.delay * RATE as f32).round() as usize;
    let mut samples = vec![0.0; silent];
    samples.extend(sound.description.render(sound.step, RATE));
    samples
}

/// Asserts that the left channel of `frames` is `base` plus one gain times the sum of
/// `voices`, each from the first frame.
pub fn assert_mix(frames: &[[f32; 2]], base: f32, voices: &[Vec<f32>]) {
    let sum: Vec<f32> = (0..frames.len())
        .map(|k| {
            voices
                .iter()
                .map(|v| v.get(k).copied().unwrap_or(0.0))
                .sum()
        })
        .collect();
    let (top, _) = (sum.iter().enumerate()).fold((0, 0.0_f32), |(at, high), (k, s)| {
        if s.abs() > high {
            (k, s.abs())
        } else {
            (at, high)
        }
    });
    let gain = (frames[top][0] - base) / sum[top];
    let largest = sum[top].abs() * gain.abs();
    for (k, (frame, expected)) in frames.iter().zip(&sum).enumerate() {
        let error = (frame[0] - base - gain * expected).abs();
        assert!(
            error <= 2e-3 * largest,
            "sample {k}: {} against {}",
            frame[0],
            base + gain * expected
        );
    }
}

/// A character that stands on a floor of `surface` at x, after the surfaces loaded.
fn on(surface: Option<&str>) -> (App, Entity) {
    let mut app = world();
    floor(&mut app, surface);
    let character = standing(&mut app, 0.0);
    load(&mut app);
    run(&mut app, 10);
    (app, character)
}

/// Criterion 1: on gravel each step starts one voice of the gravel steps with the step's
/// values; without a surface, or with one that is loading, missing, wrong or without steps,
/// steps start no voice and the stride goes on.
#[test]
fn req_audio_026_the_ground_chooses_the_steps_and_without_a_surface_they_are_silent() {
    let gravel = steps_of(include_str!("../../../../assets/surfaces/gravel.vsurface"));
    let (mut app, character) = on(Some(GRAVEL));
    walk(&mut app, character, Vec3::X * 1.4);
    run(&mut app, 600);
    let (taken, sounds) = (taken_by(&app, character), started(&app));
    assert_eq!(taken.len(), 20);
    assert_eq!(sounds.len(), 20);
    for (step, (_, sound)) in taken.iter().zip(&sounds) {
        assert_eq!(sound.description, gravel);
        assert_eq!(sound.step.force, step.force);
        assert_eq!(sound.step.gap, step.gap);
        assert_eq!(sound.step.seed, StepDraw::of(step.seed).tuning);
        assert_eq!(sound.delay, step.delay);
    }

    for surface in [None, Some(MISSING), Some(WRONG), Some(STONE)] {
        let (mut app, character) = on(surface);
        walk(&mut app, character, Vec3::X * 1.4);
        run(&mut app, 600);
        assert_eq!(taken_by(&app, character).len(), 20, "{surface:?}");
        assert!(started(&app).is_empty(), "{surface:?}");
    }

    // The reads of files wait, so the gravel is still loading when the walk starts; then it
    // loads, and the next steps sound at their places in the stride.
    let files = Files::default();
    let mut app = world_of(&files, 32, Vec3::new(0.0, 1.6, 0.0));
    files.close();
    floor(&mut app, Some(GRAVEL));
    let character = standing(&mut app, 0.0);
    run(&mut app, 10);
    walk(&mut app, character, Vec3::X * 1.4);
    run(&mut app, 60);
    let loading = taken_by(&app, character).len();
    let silent = started(&app).len();
    files.open();
    settle(&mut app);
    run(&mut app, 60);
    assert_eq!((loading, silent), (2, 0), "the gravel is loading");
    assert_eq!(taken_by(&app, character).len(), 4, "the stride goes on");
    assert!(!started(&app).is_empty(), "the gravel is loaded");
}

/// Criterion 1: walking from a floor without a surface onto gravel, the first step on the
/// gravel sounds at its place in the stride.
#[test]
fn req_audio_026_a_walk_onto_gravel_sounds_from_its_first_step_there() {
    let mut app = world();
    floor_between(&mut app, (-50.0, 2.0), None);
    floor_between(&mut app, (2.0, 50.0), Some(GRAVEL));
    let character = standing(&mut app, 0.0);
    load(&mut app);
    run(&mut app, 10);
    walk(&mut app, character, Vec3::X * 1.4);
    let mut steps = Vec::new();
    for _ in 0..300 {
        let (taken_before, started_before) = (taken(&app).len(), started(&app).len());
        run(&mut app, 1);
        let x = place(&app, character).x;
        let sounded = started(&app).len() - started_before;
        steps.extend(taken(&app)[taken_before..].iter().map(|_| (x, sounded)));
    }
    assert_eq!(steps.len(), 10, "the stride goes on");
    for (x, sounded) in steps {
        if x > 2.0 + RADIUS {
            assert_eq!(sounded, 1, "on the gravel at {x}");
        } else if x < 2.0 - RADIUS {
            assert_eq!(sounded, 0, "before the gravel at {x}");
        }
    }
}

/// Criterion 2: each step sounds the ground of its own fixed step, from gravel to wood, and a
/// landing sounds what the character lands on.
#[test]
fn req_audio_026_each_step_sounds_the_ground_of_its_fixed_step() {
    let gravel = steps_of(include_str!("../../../../assets/surfaces/gravel.vsurface"));
    let wood = steps_of(include_str!("../../../../assets/surfaces/wood.vsurface"));
    let mut app = world();
    floor_between(&mut app, (-50.0, 2.0), Some(GRAVEL));
    floor_between(&mut app, (2.0, 50.0), Some(WOOD));
    let character = standing(&mut app, 0.0);
    load(&mut app);
    run(&mut app, 10);
    walk(&mut app, character, Vec3::X * 1.4);
    let mut sounded = Vec::new();
    for _ in 0..300 {
        let before = started(&app).len();
        run(&mut app, 1);
        let x = place(&app, character).x;
        sounded.extend(
            started(&app)[before..]
                .iter()
                .map(|(_, sound)| (x, sound.clone())),
        );
    }
    assert_eq!(sounded.len(), 10);
    for (x, sound) in &sounded {
        let expected = if *x < 2.0 { &gravel } else { &wood };
        if (x - 2.0).abs() > RADIUS {
            assert_eq!(&sound.description, expected, "at {x}");
        }
    }

    let mut app = world();
    floor(&mut app, Some(WOOD));
    crate::common::character(&mut app, Vec3::new(0.0, STANDING + 0.5, 0.0));
    load(&mut app);
    run(&mut app, 60);
    let landing: Vec<StepSound> = started(&app).into_iter().map(|(_, sound)| sound).collect();
    assert_eq!(landing.len(), 2);
    assert!(landing.iter().all(|sound| sound.description == wood));
}

/// Criterion 3: a step is heard from the character: louder on the left when it walks 4 m to
/// the left of the listener; beyond 500 m it starts no voice.
#[test]
fn req_audio_026_a_step_is_heard_from_the_character() {
    let mut app = world();
    floor(&mut app, Some(GRAVEL));
    let character = standing(&mut app, -4.0);
    load(&mut app);
    run(&mut app, 10);
    walk(&mut app, character, Vec3::NEG_Z * 1.4);
    let mut frames = Vec::new();
    for _ in 0..120 {
        run(&mut app, 1);
        frames.extend(render(&mut app, STEP));
    }
    assert!(!started(&app).is_empty());
    assert!(
        peak(&frames, 0) > 1.5 * peak(&frames, 1),
        "{} {}",
        peak(&frames, 0),
        peak(&frames, 1)
    );
    for (_, sound) in started(&app) {
        assert!((sound.point.x + 4.0).abs() < 0.01, "{:?}", sound.point);
    }

    let mut app = world();
    floor_between(&mut app, (590.0, 700.0), Some(GRAVEL));
    let character = standing(&mut app, 600.0);
    load(&mut app);
    run(&mut app, 10);
    walk(&mut app, character, Vec3::X * 1.4);
    run(&mut app, 120);
    assert_eq!(taken_by(&app, character).len(), 4);
    assert!(started(&app).is_empty(), "too far to be heard");
}

/// Criterion 4: the voice of a step starts in the frame of its fixed step, with its first
/// sample mixed with the first of a source that a system starts in that frame; its delay is
/// silence; both feet of a landing start in its frame, their delays apart.
#[test]
fn req_audio_026_a_step_starts_at_its_delay_in_the_frame_of_its_fixed_step() {
    // The frames of a walk to its first step, then the same walk again with a source that a
    // system starts in the frame of that step.
    // A walk on gravel with a source that waits to be played, up to the frame before the
    // first step: the same walk is run once to find that frame. Loading runs a varying number
    // of frames, so the frames are counted from the start of the walk.
    let walking = || {
        let (mut app, character) = on(Some(GRAVEL));
        let source = AudioSource::new(HUM).not_spatial().without_autoplay();
        let source = app.world_mut().spawn(source);
        load(&mut app);
        walk(&mut app, character, Vec3::X * 1.4);
        let start = app.world().resource::<Frames>().0;
        (app, source, start)
    };
    let (mut first, _, start) = walking();
    run_until(&mut first, (60, 1), |app| !taken(app).is_empty());
    let (frame, _) = first.world().resource::<Taken>().0[0];
    let (mut app, source, start_again) = walking();
    let before = start_again + (frame - start) - 1;
    run_until(&mut app, (60, 1), |app| {
        app.world().resource::<Frames>().0 >= before
    });
    assert!(taken(&app).is_empty(), "the step is in the next frame");
    app.world_mut()
        .get_mut::<AudioSource>(source)
        .expect("a source")
        .play();
    run(&mut app, 1);
    let sounds = started(&app);
    assert_eq!(sounds.len(), 1, "in the frame of its fixed step");
    let frames = render(&mut app, 0.4);
    assert!(frames[0][0] > 0.1, "the source from the first sample");
    assert_mix(&frames, frames[0][0], &[voice_samples(&sounds[0].1)]);

    let mut app = world();
    floor(&mut app, Some(GRAVEL));
    crate::common::character(&mut app, Vec3::new(0.0, STANDING + 0.5, 0.0));
    load(&mut app);
    run_until(&mut app, (120, 1), |app| !taken(app).is_empty());
    let landing: Vec<Vec<f32>> = started(&app)
        .iter()
        .map(|(_, sound)| voice_samples(sound))
        .collect();
    assert_eq!(landing.len(), 2, "both feet in the frame of the landing");
    let frames = render(&mut app, 0.5);
    assert_mix(&frames, 0.0, &landing);
}
