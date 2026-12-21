//! REQ-AUDIO-028 and 029: placed continuous sounds share the admission and control path.
mod common;

use vibe_audio::{
    AudioGroup, AudioListener, AudioOutput, AudioSettings, AudioSource, DripSound, FireSound,
    PourSound, StreamSound,
};
use vibe_core::ecs::Entity;
use vibe_core::{App, GlobalTransform, Transform};

fn game(max: usize, listener: bool) -> App {
    let mut app = common::app(&[("music.wav", common::level_wav(0.1, 1.0))]);
    app.world_mut().resource_mut::<AudioSettings>().max_voices = max;
    if listener {
        app.world_mut().spawn((
            AudioListener::default(),
            Transform::default(),
            GlobalTransform::default(),
        ));
    }
    app
}

fn emitter(app: &mut App, kind: usize, value: f32, x: f32) -> Entity {
    let place = Transform::from_xyz(x, 0.0, 0.0);
    let entity = app.world_mut().spawn((place, GlobalTransform::from(place)));
    write(app, entity, kind, value);
    entity
}

fn write(app: &mut App, entity: Entity, kind: usize, value: f32) {
    match kind {
        0 => {
            app.world_mut().insert(
                entity,
                DripSound {
                    drops_per_second: 10.0 * value,
                },
            );
        }
        1 => {
            app.world_mut().insert(entity, StreamSound { flow: value });
        }
        2 => {
            app.world_mut().insert(
                entity,
                PourSound {
                    flow: value,
                    fill: 0.5,
                },
            );
        }
        _ => {
            app.world_mut().insert(entity, FireSound { size: value });
        }
    }
}

fn mix(app: &mut App, blocks: usize) -> Vec<[f32; 2]> {
    let mut frames = Vec::new();
    for _ in 0..blocks {
        frames.extend(
            app.world_mut()
                .resource_mut::<AudioOutput>()
                .render(512)
                .expect("offline"),
        );
    }
    assert!(frames.iter().flatten().all(|s| s.is_finite()));
    frames
}

fn voices(app: &App) -> usize {
    app.world().resource::<AudioOutput>().voices()
}

fn peak(samples: &[[f32; 2]], side: usize) -> f32 {
    samples.iter().map(|s| s[side].abs()).fold(0.0, f32::max)
}

fn rms(samples: &[[f32; 2]], side: usize) -> f64 {
    (samples
        .iter()
        .map(|s| f64::from(s[side]).powi(2))
        .sum::<f64>()
        / samples.len() as f64)
        .sqrt()
}

fn placed(kind: usize, x: f32, listener: bool) -> Vec<[f32; 2]> {
    let mut app = game(1, listener);
    emitter(&mut app, kind, 1.0, x);
    app.update();
    assert_eq!(voices(&app), 1);
    mix(&mut app, 120)
}

#[test]
fn req_audio_028_water_changes_in_place() {
    check_changes(0..3);
}

#[test]
fn req_audio_029_fire_changes_in_place() {
    check_changes(3..4);
}

fn check_changes(kinds: std::ops::Range<usize>) {
    for kind in kinds {
        let near = placed(kind, 1.0, true);
        let far = placed(kind, 4.0, true);
        let level = rms(&near, 1);
        assert!(level > 0.0, "{kind}");
        assert_eq!(peak(&near, 0), 0.0);
        assert!((rms(&far, 1) / level / 0.25 - 1.0).abs() < 0.01, "{kind}");
        assert!(placed(kind, 1.0, false).iter().flatten().all(|s| *s == 0.0));
        let mut app = game(1, true);
        let entity = emitter(&mut app, kind, 1.0, 1.0);
        app.update();
        assert!(peak(&mix(&mut app, 120), 1) > 0.0);
        write(&mut app, entity, kind, 0.0);
        app.update();
        mix(&mut app, 48);
        assert!(mix(&mut app, 10).iter().flatten().all(|s| *s == 0.0));
        assert_eq!(voices(&app), 1);
        write(&mut app, entity, kind, 1.0);
        app.world_mut()
            .insert(entity, Transform::from_xyz(-1.0, 0.0, 0.0));
        app.update();
        let samples = mix(&mut app, 120);
        assert!(peak(&samples, 0) > peak(&samples, 1));
        app.world_mut().despawn(entity);
        app.update();
        let other = app.world_mut().spawn_empty();
        app.world_mut().set_active(other, false);
        app.update();
        let tail = mix(&mut app, 1);
        assert!(tail[240..].iter().flatten().all(|s| *s == 0.0));
        app.update();
        assert_eq!(voices(&app), 0);
    }
}

#[test]
fn req_audio_028_water_obeys_the_limit() {
    check_limit(0..3);
}

#[test]
fn req_audio_029_fire_obeys_the_limit() {
    check_limit(3..4);
}

fn music(app: &mut App) -> Entity {
    app.world_mut().spawn(
        AudioSource::new("music.wav")
            .not_spatial()
            .looping()
            .in_group(AudioGroup::Music),
    )
}

fn check_limit(kinds: std::ops::Range<usize>) {
    for kind in kinds {
        for first in [true, false] {
            let mut app = game(1, true);
            let (sound, music_entity) = if first {
                let sound = emitter(&mut app, kind, 1.0, 1.0);
                app.update();
                mix(&mut app, 120);
                (sound, music(&mut app))
            } else {
                let music = music(&mut app);
                app.update();
                (emitter(&mut app, kind, 1.0, 1.0), music)
            };
            app.update();
            assert!(app
                .world()
                .resource::<AudioOutput>()
                .is_playing(music_entity));
            assert_eq!(voices(&app), 1);
            app.world_mut().despawn(music_entity);
            app.update();
            mix(&mut app, 1);
            app.update();
            assert_eq!(voices(&app), 0);
            assert!(mix(&mut app, 120).iter().flatten().all(|s| *s == 0.0));
            match kind {
                0 => {
                    app.world_mut().remove::<DripSound>(sound);
                }
                1 => {
                    app.world_mut().remove::<StreamSound>(sound);
                }
                2 => {
                    app.world_mut().remove::<PourSound>(sound);
                }
                _ => {
                    app.world_mut().remove::<FireSound>(sound);
                }
            }
            write(&mut app, sound, kind, 1.0);
            app.update();
            assert_eq!(voices(&app), 1);
        }
    }
}

#[test]
fn req_audio_028_and_029_invalid_and_repeated_targets_keep_the_same_samples() {
    for kind in 0..4 {
        let mut a = game(1, true);
        let mut b = game(1, true);
        let entity = emitter(&mut a, kind, 1.0, 1.0);
        emitter(&mut b, kind, 1.0, 1.0);
        a.update();
        b.update();
        assert_eq!(mix(&mut a, 48), mix(&mut b, 48));
        write(&mut a, entity, kind, f32::NAN);
        a.update();
        b.update();
        assert_eq!(mix(&mut a, 48), mix(&mut b, 48));
        write(&mut a, entity, kind, 1.0);
        a.update();
        b.update();
        assert_eq!(mix(&mut a, 48), mix(&mut b, 48));
    }
}
