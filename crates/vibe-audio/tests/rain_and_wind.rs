//! REQ-AUDIO-021 to 023 through the same players and mixer as a live game.
mod common;
#[path = "../src/synth/weather/spectrum.rs"]
mod spectrum;
use vibe_audio::{
    AudioOutput, AudioOutputKind, AudioPlugin, AudioSettings, AudioVolumes, RainSound, SoundWaits,
    WindSound,
};
use vibe_core::App;

fn game(max: usize) -> App {
    let mut app = App::new();
    app.world_mut().insert_resource(AudioSettings {
        output: AudioOutputKind::Offline { sample_rate: 48000 },
        max_voices: max,
        ..Default::default()
    });
    app.add_plugin(AudioPlugin);
    app
}
fn rain(n: f32) -> RainSound {
    RainSound {
        drops_per_second: n,
        priority: 0,
    }
}
fn wind(speed: f32) -> WindSound {
    WindSound {
        speed,
        gustiness: 0.,
        priority: 0,
    }
}
fn voices(app: &App) -> usize {
    app.world().resource::<AudioOutput>().voices()
}
fn mix(app: &mut App, n: usize) -> Vec<[f32; 2]> {
    app.world_mut()
        .resource_mut::<AudioOutput>()
        .render(n)
        .expect("offline")
}

fn render(app: &mut App, n: usize) -> Vec<[f32; 2]> {
    let mut frames = Vec::with_capacity(n);
    while frames.len() < n {
        frames.extend(mix(app, 512.min(n - frames.len())));
    }
    assert!(frames.iter().flatten().all(|v| v.is_finite()));
    frames
}

fn peak(samples: &[[f32; 2]]) -> f32 {
    samples.iter().flatten().map(|x| x.abs()).fold(0., f32::max)
}

/// RMS level, fraction in the rain band and centroid in the wind band.
fn measure(drops: Option<f32>, speed: f32) -> (f64, f64, f64) {
    let mut app = game(1);
    if let Some(n) = drops {
        app.world_mut().spawn(rain(n));
    } else {
        app.world_mut().spawn(wind(speed));
    }
    app.update();
    render(&mut app, 5120);
    let samples = render(&mut app, 480_000);
    let power = samples
        .iter()
        .flatten()
        .map(|&x| f64::from(x).powi(2))
        .sum::<f64>();
    let (mut band, mut all, mut weight, mut moment) = (0., 0., 0., 0.);
    for side in [0, 1] {
        let signal: Vec<_> = samples.iter().map(|f| f[side]).collect();
        for (f, p) in spectrum::welch(&signal, 48000, 8192) {
            if (20.0..=20000.).contains(&f) {
                all += p;
            }
            if (60.0..=9000.).contains(&f) {
                band += p;
            }
            if (100.0..=4000.).contains(&f) {
                moment += p * f;
                weight += p;
            }
        }
    }
    ((power / 960_000.).sqrt(), band / all, moment / weight)
}

#[test]
fn req_audio_021_rain_through_the_output_grows_with_the_drops() {
    let [a, b, c] = [70., 300., 2200.].map(|n| measure(Some(n), 0.));
    assert!(
        a.0 > 0. && a.0 < b.0 && b.0 < c.0 && c.1 >= 0.8,
        "{a:?} {b:?} {c:?}"
    );
    let mut app = game(1);
    let e = app.world_mut().spawn(rain(400.));
    for n in [400., 600., 400.] {
        app.world_mut().insert(e, rain(n));
        app.update();
        assert!(peak(&render(&mut app, 48000)) > 0.);
    }
}

#[test]
fn req_audio_022_wind_through_the_output_is_louder_and_brighter_with_the_speed() {
    let [a, b, c] = [5., 10., 20.].map(|speed| measure(None, speed));
    assert!(
        a.0 > 0. && a.0 < b.0 && b.0 < c.0 && c.2 >= a.2 + 100.,
        "{a:?} {b:?} {c:?}"
    );
    let mut app = game(1);
    let e = app.world_mut().spawn(wind(8.));
    for speed in [8., 10., 8.] {
        app.world_mut().insert(e, wind(speed));
        app.update();
        assert!(peak(&render(&mut app, 48000)) > 0.);
    }
}

fn sequence(writes: &[(f32, f32)], repeat: bool) -> Vec<[f32; 2]> {
    let mut app = game(1);
    let e = app.world_mut().spawn(wind(0.));
    for &(speed, gustiness) in writes {
        app.world_mut().insert(
            e,
            WindSound {
                speed,
                gustiness,
                priority: 0,
            },
        );
        app.update();
    }
    let mut samples = Vec::new();
    for _ in 0..15 {
        if repeat {
            let sound = *app.world().get::<WindSound>(e).expect("wind");
            app.world_mut().insert(e, sound);
        }
        app.update();
        samples.extend(mix(&mut app, 512));
    }
    samples
}

#[test]
fn req_audio_023_the_voice_takes_the_latest_whole_values_at_each_buffer() {
    let direct = sequence(&[(15., 0.9)], false);
    assert_eq!(sequence(&[(5., 0.), (10., 0.5), (15., 0.9)], false), direct);
    assert_eq!(sequence(&[(15., 0.1), (f32::NAN, 0.9)], false), direct);
    assert_ne!(sequence(&[(15., 0.)], false), direct);
    assert_ne!(sequence(&[(10., 0.9)], false), direct);
}

#[test]
fn req_audio_023_values_that_do_not_change_change_nothing() {
    let writes = &[(13., 0.75)];
    assert_eq!(sequence(writes, false), sequence(writes, true));
}

fn changing() -> Vec<[f32; 2]> {
    let mut app = game(2);
    let e = app.world_mut().spawn((rain(0.), wind(0.)));
    let mut samples = Vec::new();
    for i in 0..938 {
        let v = if i % 2 == 0 { 1. } else { 0. };
        app.world_mut().insert(
            e,
            (
                rain(v * 10000.),
                WindSound {
                    speed: v * 20.,
                    gustiness: v,
                    priority: 0,
                },
            ),
        );
        app.update();
        samples.extend(mix(&mut app, 512));
    }
    samples
}

#[test]
fn req_audio_023_values_written_in_every_frame_stay_smooth() {
    let samples = changing();
    assert!(samples.iter().flatten().all(|x| x.is_finite()));
    assert!(peak(&samples) > 0.);
}

#[test]
fn req_audio_023_the_same_schedule_gives_the_same_samples() {
    assert_eq!(changing(), changing());
}

#[test]
fn req_audio_023_a_voice_starts_from_silence_and_fades_out_when_removed() {
    let mut app = game(1);
    let e = app.world_mut().spawn(wind(20.));
    app.update();
    let samples = render(&mut app, 5120);
    assert_eq!(samples[0], [0.; 2]);
    assert!(peak(&samples) > 0.);
    app.world_mut().remove::<WindSound>(e);
    app.update();
    assert_eq!(voices(&app), 0);
    let tail = mix(&mut app, 512);
    assert!(peak(&tail[..239]) > 0.);
    assert_eq!(peak(&tail[240..]), 0.);
}

#[test]
fn req_audio_023_a_component_removed_before_its_first_buffer_leaves_nothing() {
    let mut app = game(1);
    let e = app.world_mut().spawn(rain(10000.));
    app.update();
    assert_eq!(voices(&app), 1);
    app.world_mut().despawn(e);
    app.update();
    assert_eq!(voices(&app), 0);
    assert_eq!(peak(&mix(&mut app, 512)), 0.);
}

#[test]
fn req_audio_023_a_component_added_again_while_fading_is_admitted_as_a_new_sound() {
    let mut app = game(1);
    let e = app.world_mut().spawn(rain(10000.));
    app.update();
    let first = render(&mut app, 5120);
    app.world_mut().remove::<RainSound>(e);
    app.world_mut().insert(e, rain(10000.));
    app.update();
    assert_eq!(voices(&app), 1);
    let next = render(&mut app, 5120);
    assert!(peak(&next[512..]) > 0.);
    assert_ne!(first[512..], next[512..]);
}

#[test]
fn req_audio_023_rain_and_wind_follow_the_limit_on_sounds() {
    let mut app = game(1);
    let e = app.world_mut().spawn(rain(10000.));
    app.update();
    render(&mut app, 5120);
    let stronger = WindSound {
        priority: 1,
        ..wind(0.)
    };
    app.world_mut().insert(e, stronger);
    app.update();
    assert_eq!(voices(&app), 1);
    let tail = mix(&mut app, 512);
    assert!(peak(&tail[..239]) > 0.);
    assert_eq!(peak(&tail[240..]), 0.);
    app.world_mut().spawn(rain(5000.));
    app.update();
    app.world_mut().remove::<WindSound>(e);
    app.update();
    assert_eq!(voices(&app), 0);
    assert_eq!(peak(&render(&mut app, 5120)), 0.);
    assert_eq!(
        app.world()
            .get::<RainSound>(e)
            .expect("rain")
            .drops_per_second,
        10000.
    );
}

#[test]
fn req_audio_023_weather_uses_the_effects_bus() {
    let mut app = game(1);
    app.world_mut().resource_mut::<AudioVolumes>().effects = 0.;
    app.world_mut().spawn(wind(20.));
    app.update();
    assert_eq!(peak(&render(&mut app, 5120)), 0.);
    app.world_mut().resource_mut::<AudioVolumes>().effects = 1.;
    app.update();
    assert!(peak(&render(&mut app, 5120)) > 0.);
}

#[test]
fn req_audio_023_weather_competes_with_an_ordinary_source_in_the_same_frame() {
    let mut app = common::app(&[("hum.wav", common::level_wav(0.25, 1.0))]);
    app.world_mut().resource_mut::<AudioSettings>().max_voices = 1;
    let hum = common::spawn(
        &mut app,
        vibe_audio::AudioSource::new("hum.wav").with_priority(-1),
    );
    let shower = app.world_mut().spawn(rain(2200.));
    app.update();
    assert_eq!(
        common::output(&app).ended(hum),
        Some(vibe_audio::SoundEnd::Refused)
    );
    assert_eq!(voices(&app), 1);
    assert!(peak(&render(&mut app, 5120)) > 0.);
    app.world_mut().remove::<RainSound>(shower);
    let next = common::spawn(
        &mut app,
        vibe_audio::AudioSource::new("hum.wav").with_priority(-1),
    );
    app.update();
    assert!(common::output(&app).is_playing(next));
    assert_eq!(voices(&app), 1);
}

#[test]
fn req_core_028_weather_suspends_and_continues_at_the_same_sample() {
    let mut app = common::app(&[]);
    let e = app.world_mut().spawn((rain(2200.), wind(12.)));
    app.update();
    let mut heard = render(&mut app, 5120);
    assert!(app.world_mut().set_active(e, false));
    app.update();
    assert_eq!(voices(&app), 2);
    assert_eq!(peak(&mix(&mut app, 512)), 0.);
    assert!(app.world_mut().set_active(e, true));
    app.update();
    heard.extend(mix(&mut app, 512));
    let mut reference = common::app(&[]);
    reference.world_mut().spawn((rain(2200.), wind(12.)));
    reference.update();
    assert_eq!(heard, render(&mut reference, 5632));
}

#[test]
fn req_scene_045_rain_and_wind_that_wait_are_not_heard() {
    let mut app = game(8);
    let world = app.world_mut();
    let both = [
        world.spawn((rain(200.), SoundWaits)),
        world.spawn((wind(12.), SoundWaits)),
    ];
    app.update();
    assert_eq!(voices(&app), 0);
    for entity in both {
        app.world_mut().remove::<SoundWaits>(entity);
    }
    app.update();
    assert!(voices(&app) > 0);
    assert!(render(&mut app, 48_000).iter().flatten().any(|v| *v != 0.));
}
