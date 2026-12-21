//! REQ-CORE-028 criterion 6. Compare individual mixed frames across suspension.

mod common;

use common::*;
use vibe_assets::{AssetNames, Assets, LoadState};
use vibe_audio::{AudioListener, AudioOutput, AudioSettings, AudioSource, Sound};
use vibe_core::ecs::Entity;
use vibe_core::{App, GlobalTransform, Transform};

const FILE: &str = "cue.wav";

fn frames(app: &mut App, count: usize) -> Vec<[f32; 2]> {
    app.world_mut()
        .resource_mut::<AudioOutput>()
        .render(count)
        .expect("offline")
}

fn active(app: &mut App, entity: Entity, on: bool) {
    assert!(app.world_mut().set_active(entity, on));
    app.update();
}

fn cue() -> (App, Entity) {
    let mut app = app(&[(FILE, wav(RATE, &[0.25, 0.5, -0.75, -0.25]))]);
    let source = spawn(&mut app, AudioSource::new(FILE).looping());
    (app, source)
}

#[test]
fn req_core_028_loop_freezes_at_the_next_sample_and_keeps_its_voice() {
    let (mut app, source) = cue();
    app.update();
    assert!(near(frames(&mut app, 1)[0][0], 0.25, 0.001));
    active(&mut app, source, false);
    for _ in 0..2 {
        assert!(!output(&app).is_playing(source));
        assert_eq!(output(&app).voices(), 1);
        assert_eq!(frames(&mut app, 513), vec![[0.0; 2]; 513]);
        app.update();
    }
    active(&mut app, source, true);
    for (sample, expected) in frames(&mut app, 4).iter().zip([0.5, -0.75, -0.25, 0.25]) {
        assert!(near(sample[0], expected, 0.001));
    }
}

#[test]
fn req_core_028_suspension_preserves_resampling_and_natural_end() {
    let data: Vec<f32> = (0..200).map(|i| (i as f32 * 0.12).sin()).collect();
    let setup = || {
        let mut app = app(&[(FILE, wav(22050, &data))]);
        let source = spawn(&mut app, AudioSource::new(FILE));
        app.update();
        (app, source)
    };
    let (mut app, source) = setup();
    let (mut control, _) = setup();
    assert_eq!(frames(&mut app, 37), frames(&mut control, 37));
    active(&mut app, source, false);
    assert_eq!(frames(&mut app, 101), vec![[0.0; 2]; 101]);
    active(&mut app, source, true);
    assert_eq!(frames(&mut app, 800), frames(&mut control, 800));
    app.update();
    assert_eq!(output(&app).voices(), 0);
    active(&mut app, source, false);
    active(&mut app, source, true);
    assert_eq!(frames(&mut app, 64), vec![[0.0; 2]; 64]);
}

#[test]
fn req_core_028_initial_off_explicit_pause_and_last_request() {
    let (mut app, source) = cue();
    assert!(app.world_mut().start_inactive(source));
    app.update();
    assert_eq!(output(&app).voices(), 0);
    assert_eq!(frames(&mut app, 8), [[0.0; 2]; 8]);
    active(&mut app, source, true);
    assert!(near(frames(&mut app, 1)[0][0], 0.25, 0.001));
    app.world_mut()
        .get_mut::<AudioSource>(source)
        .expect("source")
        .pause();
    app.update();
    active(&mut app, source, false);
    active(&mut app, source, true);
    assert!(!output(&app).is_playing(source));
    assert_eq!(frames(&mut app, 600), vec![[0.0; 2]; 600]);
    active(&mut app, source, false);
    app.world_mut()
        .get_mut::<AudioSource>(source)
        .expect("source")
        .resume();
    app.update();
    active(&mut app, source, true);
    assert!(near(frames(&mut app, 1)[0][0], 0.5, 0.001));
    active(&mut app, source, false);
    app.world_mut()
        .get_mut::<AudioSource>(source)
        .expect("source")
        .play();
    app.update();
    app.world_mut()
        .get_mut::<AudioSource>(source)
        .expect("source")
        .stop();
    app.update();
    assert_eq!(output(&app).voices(), 1);
    active(&mut app, source, true);
    assert_eq!(frames(&mut app, 600), vec![[0.0; 2]; 600]);
    assert_eq!(output(&app).voices(), 0);
}

#[test]
fn req_core_028_inactive_voice_can_be_displaced_but_never_restarts() {
    let (mut app, source) = cue();
    app.world_mut().resource_mut::<AudioSettings>().max_voices = 1;
    app.update();
    active(&mut app, source, false);
    let sibling = spawn(&mut app, AudioSource::new(FILE).with_priority(1).looping());
    app.update();
    assert!(output(&app).is_playing(sibling));
    assert_eq!(output(&app).voices(), 1);
    assert!(near(frames(&mut app, 1)[0][0], 0.25, 0.001));
    active(&mut app, source, true);
    assert!(!output(&app).is_playing(source));
    assert!(output(&app).is_playing(sibling));
}

#[test]
fn req_core_028_load_success_failure_and_stop_wait_for_return() {
    for (failed, stop) in [(false, false), (true, false), (false, true)] {
        let mut app = app(&[]);
        let handle = app
            .world_mut()
            .resource_mut::<AssetNames>()
            .handle::<Sound>(FILE);
        app.world_mut()
            .resource_mut::<Assets<Sound>>()
            .set_load_state(&handle, LoadState::Loading);
        let source = spawn(&mut app, AudioSource::new(FILE));
        app.update();
        active(&mut app, source, false);
        let mut sounds = app.world_mut().resource_mut::<Assets<Sound>>();
        if failed {
            sounds.set_load_state(&handle, LoadState::Failed("invalid recording".into()));
        } else {
            sounds.insert_with_id(
                handle.id(),
                Sound::decode(level_wav(0.5, 0.1)).expect("sound"),
            );
        }
        if stop {
            app.world_mut()
                .get_mut::<AudioSource>(source)
                .expect("source")
                .stop();
        }
        app.update();
        assert!(output(&app).is_waiting(source));
        assert_eq!(output(&app).voices(), 0);
        active(&mut app, source, true);
        assert!(!output(&app).is_waiting(source));
        assert_eq!(output(&app).is_playing(source), !(failed || stop));
        let expected = if failed || stop { 0.0 } else { 0.5 };
        assert!(near(frames(&mut app, 1)[0][0], expected, 0.001));
    }
}

#[test]
fn req_core_028_inactive_listener_leaves_non_spatial_sibling_unchanged() {
    let mut app = app(&[(FILE, level_wav(0.25, 0.1))]);
    let listener = app.world_mut().spawn((
        AudioListener::default(),
        Transform::default(),
        GlobalTransform::default(),
    ));
    spawn_at(&mut app, AudioSource::new(FILE).looping(), glam::Vec3::ZERO);
    spawn(&mut app, AudioSource::new(FILE).looping());
    app.update();
    assert!(near(frames(&mut app, 1)[0][0], 0.5, 0.001));
    active(&mut app, listener, false);
    assert!(frames(&mut app, 3000)
        .iter()
        .all(|sample| near(sample[0], 0.25, 0.001)));
    active(&mut app, listener, true);
    let sample = frames(&mut app, 3000)[2999];
    assert!(near(sample[0], 0.5, 0.001));
}

#[test]
fn req_core_028_replay_while_off_replaces_the_suspended_voice_on_return() {
    let (mut app, source) = cue();
    app.update();
    frames(&mut app, 2);
    active(&mut app, source, false);
    app.world_mut()
        .get_mut::<AudioSource>(source)
        .expect("source")
        .play();
    app.update();
    assert_eq!(frames(&mut app, 20), vec![[0.0; 2]; 20]);
    active(&mut app, source, true);
    assert_eq!(output(&app).voices(), 1);
    let sound = frames(&mut app, 600);
    let first = sound.iter().find(|frame| frame[0] != 0.0).expect("replay");
    assert!(near(first[0], 0.25, 0.001));
}

#[test]
fn req_core_028_pause_while_off_holds_a_load_that_arrives_before_return() {
    let mut app = app(&[]);
    let handle = app
        .world_mut()
        .resource_mut::<AssetNames>()
        .handle::<Sound>(FILE);
    app.world_mut()
        .resource_mut::<Assets<Sound>>()
        .set_load_state(&handle, LoadState::Loading);
    let source = spawn(&mut app, AudioSource::new(FILE));
    app.update();
    active(&mut app, source, false);
    app.world_mut()
        .get_mut::<AudioSource>(source)
        .expect("source")
        .pause();
    let sound = Sound::decode(wav(RATE, &[0.25, 0.75])).expect("short cue");
    app.world_mut()
        .resource_mut::<Assets<Sound>>()
        .insert_with_id(handle.id(), sound);
    app.update();
    assert_eq!(output(&app).voices(), 0);
    active(&mut app, source, true);
    assert_eq!(output(&app).voices(), 1);
    assert!(!output(&app).is_playing(source));
    assert_eq!(frames(&mut app, 8), [[0.0; 2]; 8]);
    app.world_mut()
        .get_mut::<AudioSource>(source)
        .expect("source")
        .resume();
    app.update();
    assert!(near(frames(&mut app, 1)[0][0], 0.25, 0.001));
}

#[test]
fn req_core_028_a_suspended_voice_is_silent_before_the_first_input_system() {
    let (mut app, source) = cue();
    app.update();
    assert!(output(&app).is_playing(source));
    app.add_system_in(
        vibe_core::Phase::Input,
        vibe_core::ecs::world_system(move |world: &mut vibe_core::World| {
            let mut output = world.resource_mut::<AudioOutput>();
            assert!(!output.is_playing(source));
            assert_eq!(output.render(3).expect("offline"), [[0.0; 2]; 3]);
        }),
    );
    active(&mut app, source, false);
}
