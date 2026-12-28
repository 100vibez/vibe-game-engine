//! REQ-AUDIO-031: a game makes the samples of a sound while it plays, and the sound is
//! played as any other.

mod common;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use common::*;
use vibe_assets::{AssetNames, Assets};
use vibe_audio::{AudioSource, Sound};
use vibe_core::App;

/// The name of the sound of these tests, which no file has.
const NAME: &str = "made/tone";

/// An app that has `sound` under [`NAME`].
fn app_with(sound: Sound) -> App {
    let mut app = app(&[]);
    let world = app.world_mut();
    let handle = world.resource_mut::<AssetNames>().handle::<Sound>(NAME);
    let mut sounds = world.resource_mut::<Assets<Sound>>();
    let _ = sounds.insert_with_id(handle.id(), sound);
    app
}

/// A sound that gives the level that the game has now, in thousandths.
fn level(of_the_game: &Arc<AtomicU32>) -> Sound {
    let level = of_the_game.clone();
    Sound::made_by(move |_| {
        let level = level.clone();
        move || Some([level.load(Ordering::Relaxed) as f32 / 1000.0; 2])
    })
}

/// A sound that ends after `frames` frames of 0.5.
fn short(frames: u32) -> Sound {
    Sound::made_by(move |_| {
        let mut left = frames;
        move || {
            left = left.checked_sub(1)?;
            Some([0.5; 2])
        }
    })
}

#[test]
fn req_audio_031_a_number_of_the_game_is_heard_while_the_sound_plays() {
    let now = Arc::new(AtomicU32::new(200));
    let mut app = app_with(level(&now));
    let source = spawn(&mut app, AudioSource::new(NAME));
    app.update();
    let before = render(&mut app, 0.1);
    now.store(600, Ordering::Relaxed);
    let after = render(&mut app, 0.1);
    assert!(near(before[4_000][0], 0.2, 1e-3), "{:?}", before[4_000]);
    assert!(near(after[4_000][0], 0.6, 1e-3), "{:?}", after[4_000]);
    assert!(output(&app).is_playing(source));
}

#[test]
fn req_audio_031_the_function_gets_the_rate_of_the_output_and_each_side_is_kept() {
    let asked = Arc::new(AtomicU32::new(0));
    let seen = asked.clone();
    let mut app = app_with(Sound::made_by(move |rate| {
        seen.store(rate, Ordering::Relaxed);
        || Some([0.4, -0.1])
    }));
    spawn(&mut app, AudioSource::new(NAME).with_volume(0.5));
    app.update();
    let frames = render(&mut app, 0.1);
    assert_eq!(asked.load(Ordering::Relaxed), RATE);
    let [left, right] = frames[4_000];
    assert!(
        near(left, 0.2, 1e-3) && near(right, -0.05, 1e-3),
        "{left} {right}"
    );
}

#[test]
fn req_audio_031_the_sound_ends_when_the_function_does_and_a_loop_starts_a_new_play() {
    for looped in [false, true] {
        let mut app = app_with(short(2_000));
        let source = AudioSource::new(NAME);
        let source = if looped { source.looping() } else { source };
        let entity = spawn(&mut app, source);
        app.update();
        let heard = heard_frames(&render(&mut app, 0.2));
        app.update();
        assert_eq!(output(&app).is_playing(entity), looped);
        if looped {
            assert!(heard > 9_000, "{heard} frames heard");
        } else {
            assert!((2_000..=2_512).contains(&heard), "{heard} frames heard");
        }
    }
}

#[test]
fn req_audio_031_a_loop_without_a_frame_ends_and_a_sample_that_is_no_number_is_silent() {
    let mut app = app_with(short(0));
    let entity = spawn(&mut app, AudioSource::new(NAME).looping());
    app.update();
    assert_eq!(heard_frames(&render(&mut app, 0.05)), 0);
    app.update();
    assert!(!output(&app).is_playing(entity));

    let mut app = app_with(Sound::made_by(|_| || Some([f32::NAN, f32::INFINITY])));
    spawn(&mut app, AudioSource::new(NAME));
    app.update();
    let frames = render(&mut app, 0.05);
    assert!(frames.iter().all(|frame| *frame == [0.0, 0.0]));
}

#[test]
fn req_audio_031_it_pauses_and_stops_as_any_other_sound() {
    let now = Arc::new(AtomicU32::new(500));
    let mut app = app_with(level(&now));
    let entity = spawn(&mut app, AudioSource::new(NAME));
    app.update();
    render(&mut app, 0.05);
    let ask = |app: &mut App, request: fn(&mut AudioSource)| {
        let mut source = app.world_mut().get_mut::<AudioSource>(entity);
        request(source.as_mut().expect("the source"));
        app.update();
        heard_frames(&render(app, 0.05))
    };
    assert_eq!(ask(&mut app, AudioSource::pause), 0);
    assert!(ask(&mut app, AudioSource::resume) > 2_000);
    assert_eq!(ask(&mut app, AudioSource::stop), 0);
    assert_eq!(output(&app).voices(), 0);
}
