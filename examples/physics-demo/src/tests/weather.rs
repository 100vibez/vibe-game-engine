//! Criterion 4: the rain and wind keys, and how loud each setting is.

use vibe_engine::core::WindowReport;
use vibe_engine::prelude::*;

use super::{between, rms, silent, Demo, WoodFile, SECOND};
use crate::weather::{Weather, RAIN, WIND};

/// The values that the weather voices receive: (drops per second, wind speed, gustiness).
fn received(demo: &mut Demo) -> (f32, f32, f32) {
    let world = demo.app.world_mut();
    let mut query = world.query::<(&RainSound, &WindSound)>();
    let (rain, wind) = query.iter(world).next().expect("the weather");
    (rain.drops_per_second, wind.speed, wind.gustiness)
}

/// Checks that the voices receive the settings at positions `rain` and `wind`.
fn check(demo: &mut Demo, rain: usize, wind: usize) {
    let weather = *demo.app.world().resource::<Weather>();
    assert_eq!((weather.rain, weather.wind), (rain, wind), "the positions");
    assert_eq!(
        received(demo),
        (RAIN[rain], WIND[wind], 0.0),
        "the voices follow"
    );
}

/// Presses `keys` together in one frame and lets them go in the next.
fn press_together(demo: &mut Demo, keys: &[KeyCode]) {
    let reports = |pressed| -> Vec<WindowReport> {
        let keys = keys.iter();
        keys.map(|&key| WindowReport::Key { key, pressed })
            .collect()
    };
    demo.frame(&reports(true));
    demo.frame(&reports(false));
}

/// Steps one control through all its positions and back, with its two keys.
fn step_through(demo: &mut Demo, (up, down): (KeyCode, KeyCode), rain: bool) {
    let other = |demo: &Demo| {
        let weather = demo.app.world().resource::<Weather>();
        if rain {
            weather.wind
        } else {
            weather.rain
        }
    };
    let fixed = other(demo);
    let place = |at: usize| if rain { (at, fixed) } else { (fixed, at) };
    for at in 1..4 {
        demo.tap(up);
        check(demo, place(at).0, place(at).1);
        press_together(demo, &[up, down]);
        check(demo, place(at).0, place(at).1);
    }
    demo.tap(up);
    check(demo, place(3).0, place(3).1);
    press_together(demo, &[up, down]);
    check(demo, place(3).0, place(3).1);
    for at in (0..3).rev() {
        demo.tap(down);
        check(demo, place(at).0, place(at).1);
    }
    demo.tap(down);
    check(demo, place(0).0, place(0).1);
    assert_eq!(other(demo), fixed, "the other control keeps its setting");
}

#[test]
fn req_audio_030_weather_keys() {
    let mut demo = Demo::start(WoodFile::Shipped);
    check(&mut demo, 0, 0);
    demo.key(KeyCode::X, true);
    demo.run(SECOND);
    check(&mut demo, 1, 0);
    demo.key(KeyCode::X, false);
    demo.tap(KeyCode::Z);
    step_through(&mut demo, (KeyCode::X, KeyCode::Z), true);
    demo.tap(KeyCode::X);
    step_through(&mut demo, (KeyCode::V, KeyCode::C), false);
    check(&mut demo, 1, 0);
}

/// The RMS of 10 s of one sound at each of its positions, after a second to settle each,
/// starting from a quiet demo; checks that zero is silent.
fn levels(up: KeyCode) -> Vec<f32> {
    let mut demo = Demo::start(WoodFile::Shipped);
    demo.tap(KeyCode::R);
    let quiet = demo.frames();
    demo.run(SECOND);
    assert!(
        silent(between(&demo.samples, quiet, demo.frames())),
        "zero is silent"
    );
    let mut levels = Vec::new();
    for _ in 1..4 {
        demo.tap(up);
        demo.run(SECOND);
        let from = demo.frames();
        demo.run(10 * SECOND);
        levels.push(rms(between(&demo.samples, from, demo.frames())));
    }
    levels
}

#[test]
fn req_audio_030_weather_rain_levels() {
    let levels = levels(KeyCode::X);
    assert!(levels[0] > 0.0, "rain is heard: {levels:?}");
    assert!(
        levels.windows(2).all(|w| w[1] > w[0]),
        "rain rises: {levels:?}"
    );
}

#[test]
fn req_audio_030_weather_wind_levels() {
    let levels = levels(KeyCode::V);
    assert!(levels[0] > 0.0, "wind is heard: {levels:?}");
    assert!(
        levels.windows(2).all(|w| w[1] > w[0]),
        "wind rises: {levels:?}"
    );
}

/// The RMS of two seconds of a quiet demo after `keys` were tapped.
fn level_after(keys: &[KeyCode]) -> f32 {
    let mut demo = Demo::start(WoodFile::Shipped);
    demo.tap(KeyCode::R);
    for key in keys {
        demo.tap(*key);
    }
    demo.run(SECOND);
    let from = demo.frames();
    demo.run(2 * SECOND);
    rms(between(&demo.samples, from, demo.frames()))
}

#[test]
fn req_audio_030_weather_both() {
    let rain = level_after(&[KeyCode::X, KeyCode::X]);
    let wind = level_after(&[KeyCode::V, KeyCode::V]);
    let both = level_after(&[KeyCode::X, KeyCode::X, KeyCode::V, KeyCode::V]);
    assert!(
        both > rain && both > wind,
        "both contribute: {rain}, {wind}, {both}"
    );
    let mut demo = Demo::start(WoodFile::Shipped);
    demo.tap(KeyCode::R);
    for key in [KeyCode::X, KeyCode::X, KeyCode::V, KeyCode::V] {
        demo.tap(key);
    }
    demo.run(SECOND);
    let voices = demo.app.world().resource::<AudioOutput>().voices();
    let from = demo.frames();
    for key in [KeyCode::V, KeyCode::X, KeyCode::C, KeyCode::Z] {
        demo.tap(key);
        demo.run(SECOND / 2);
        let now = demo.app.world().resource::<AudioOutput>().voices();
        assert_eq!(now, voices, "changing one restarts neither");
    }
    let to = demo.frames();
    let quiet = (from..to).any(|f| silent(between(&demo.samples, f, f + 1)));
    assert!(!quiet, "the weather plays without a gap while it changes");
}
