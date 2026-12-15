//! Each act plays its sound: a source of its file is spawned. The files are checked for
//! their level, their ends and the length of the loops.

use platformer::menus::ClearedMessage;
use platformer::mode::{Mode, CLEARED_SECONDS};
use platformer::player::FLAG;
use platformer::sound::{Effect, Music};
use platformer::ASSETS;
use vibe_engine::prelude::*;

use crate::common::{effects, forget_effects, hold, loaded, mode, music, put_player, seen};

#[test]
fn landing_jumping_and_running_play_their_sounds() {
    let mut app = loaded();
    hold(&mut app, &[], 40);
    assert_eq!(effects(&mut app), [Effect::Land], "it fell from the start");

    forget_effects(&mut app);
    hold(&mut app, &["Space"], 5);
    assert_eq!(effects(&mut app), [Effect::Jump]);
    hold(&mut app, &[], 60);
    assert_eq!(effects(&mut app), [Effect::Jump, Effect::Land]);

    // A step on every other footfall: the list `run` has four frames of 0.1 s.
    forget_effects(&mut app);
    hold(&mut app, &["ArrowRight"], 48);
    let steps = effects(&mut app)
        .iter()
        .filter(|e| **e == Effect::Step)
        .count();
    assert!((2..=3).contains(&steps), "{steps} steps in 0.8 s");
}

#[test]
fn a_drop_through_the_planks_and_a_fall_into_a_gap_play_their_sounds() {
    let mut app = loaded();
    put_player(&mut app, Vec2::new(50.5, 6.5));
    hold(&mut app, &[], 20);
    assert!(seen(&mut app).stands);
    forget_effects(&mut app);
    hold(&mut app, &["ArrowDown", "Space"], 5);
    let heard = effects(&mut app);
    assert_eq!(heard, [Effect::Drop]);

    put_player(&mut app, Vec2::new(24.5, 5.0));
    hold(&mut app, &[], 60);
    assert!(effects(&mut app).contains(&Effect::Fall));
}

#[test]
fn the_flag_plays_the_fanfare_and_the_title_comes_back() {
    let mut app = loaded();
    put_player(&mut app, Vec2::new(FLAG - 2.0, 4.5));
    hold(&mut app, &["ArrowRight"], 30);
    assert_eq!(mode(&app), Mode::Cleared);
    assert!(effects(&mut app).contains(&Effect::Flag));
    assert!(music(&mut app).is_empty(), "the fanfare alone");
    let world = app.world_mut();
    let mut message = world.query_filtered::<&Menu, With<ClearedMessage>>();
    let message = message.iter(world).next().expect("the message");
    assert!(message.visible);
    assert!(message.items[0].text().starts_with("LEVEL CLEAR!\nTIME "));

    // The character stands while the message is shown.
    let there = seen(&mut app).place;
    hold(&mut app, &["ArrowLeft"], 30);
    assert!((seen(&mut app).place.x - there.x).abs() < 1e-4);
    hold(&mut app, &[], (CLEARED_SECONDS * 60.0) as u64);
    assert_eq!(mode(&app), Mode::Title);
    assert_eq!(music(&mut app)[0].0, Music::Title);
}

/// The samples of a WAV file of the game: mono, 16 bits, as `make_sounds.py` writes them.
fn wav_samples(file: &str) -> Vec<f32> {
    let bytes = std::fs::read(format!("{ASSETS}/{file}")).expect("the file");
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(u16::from_le_bytes([bytes[22], bytes[23]]), 1, "mono");
    let data = &bytes[44..];
    let (samples, _) = data.as_chunks::<2>();
    samples
        .iter()
        .map(|pair| f32::from(i16::from_le_bytes(*pair)) / 32768.0)
        .collect()
}

#[test]
fn the_effects_are_short_below_full_scale_and_start_and_end_at_silence() {
    let highest = 10f32.powf(-1.0 / 20.0);
    for effect in Effect::ALL {
        let samples = wav_samples(effect.file());
        let peak = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
        assert!(peak < highest, "{effect:?}: a peak of {peak}");
        let ends = [samples[0], samples[samples.len() - 1]];
        assert!(ends.iter().all(|s| s.abs() < 0.01), "{effect:?}: {ends:?}");
        let seconds = samples.len() as f32 / 22050.0;
        assert!(seconds < 1.5, "{effect:?} is kept for 2 s: {seconds} s");
        let bytes = std::fs::read(format!("{ASSETS}/{}", effect.file())).expect("the file");
        Sound::decode(bytes).expect("the engine reads it");
    }
}

#[test]
fn the_music_loops_are_whole_bars_to_the_sample() {
    // 16 bars of 4 beats, at 108 and at 150 beats a minute, at 22050 samples a second.
    let loops = [(Music::Title, 784_000), (Music::Level, 564_480)];
    for (music, samples) in loops {
        let bytes = std::fs::read(format!("{ASSETS}/{}", music.file())).expect("the file");
        let sound = Sound::decode(bytes).expect("the engine reads it");
        assert_eq!(sound.sample_rate(), 22050);
        let decoded = (sound.duration().as_secs_f64() * 22050.0).round() as u64;
        assert_eq!(decoded, samples, "{music:?}: no gap at the loop point");
    }
}
