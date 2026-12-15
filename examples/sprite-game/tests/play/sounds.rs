//! Each act plays its sound: a source of its file is spawned. The files are checked for
//! their level, their ends and the length of the loops.

use sprite_game::field;
use sprite_game::hero::START;
use sprite_game::menus::FoundMessage;
use sprite_game::mode::{Mode, ALL_FOUND_SECONDS};
use sprite_game::sound::{Effect, Music};
use sprite_game::stars::{Score, StarSprite};
use sprite_game::ASSETS;
use vibe_engine::prelude::*;

use crate::common::{
    effects, forget_effects, hero, hold, loaded, mode, music, put_hero, stars_left, text,
};

#[test]
fn each_footfall_is_heard_while_the_character_walks() {
    let mut app = loaded();
    hold(&mut app, &[], 10);
    assert!(effects(&mut app).is_empty(), "no steps while it stands");
    // The list of walking has four frames of 0.13 s, and a foot comes down on two of them:
    // at the start, after 0.26 s and after 0.52 s, each heard in the frame after.
    hold(&mut app, &["ArrowDown"], 36);
    assert_eq!(effects(&mut app), [Effect::Step; 3]);
    forget_effects(&mut app);
    hold(&mut app, &[], 30);
    assert!(effects(&mut app).is_empty(), "no steps when it stops");
}

#[test]
fn a_star_plays_its_chime() {
    let mut app = loaded();
    // The nearest star is four squares to the left.
    hold(&mut app, &["A"], 40);
    forget_effects(&mut app);
    hold(&mut app, &["A"], 20);
    assert_eq!(app.world().resource::<Score>().taken, 1);
    assert!(effects(&mut app).contains(&Effect::Star));
}

/// The message after the last star, when it is shown.
fn message(app: &mut App) -> Option<String> {
    let world = app.world_mut();
    let mut found = world.query_filtered::<&Menu, With<FoundMessage>>();
    let menu = found.iter(world).next().expect("the message");
    menu.visible.then(|| menu.items[0].text().to_owned())
}

fn star_sprites(app: &mut App) -> usize {
    let world = app.world_mut();
    let mut found = world.query_filtered::<Entity, With<StarSprite>>();
    found.iter(world).count()
}

#[test]
fn the_last_star_plays_its_call_and_the_title_comes_back() {
    let mut app = loaded();
    let all = field::stars().count();
    for star in field::stars() {
        assert_eq!(message(&mut app), None);
        put_hero(&mut app, star);
        hold(&mut app, &[], 1);
    }
    // The music stops in the frame after the last star.
    hold(&mut app, &[], 1);
    assert_eq!(mode(&app), Mode::AllFound);
    let mut chimes = vec![Effect::Star; all - 1];
    chimes.push(Effect::AllStars);
    assert_eq!(effects(&mut app), chimes);
    assert!(music(&mut app).is_empty(), "the call alone");
    let shown = message(&mut app).expect("the message is shown");
    assert!(shown.starts_with("ALL STARS FOUND!\nTIME "), "{shown}");

    // The character stands while the message is shown, and the sparks go when their list
    // has ended.
    let there = hero(&mut app).0;
    hold(&mut app, &["ArrowLeft"], 30);
    let (place, _, animation) = hero(&mut app);
    assert_eq!((place, animation.list.as_str()), (there, "stand_down"));
    assert_eq!(star_sprites(&mut app), 0);

    hold(&mut app, &[], (ALL_FOUND_SECONDS * 60.0) as u64);
    assert_eq!(mode(&app), Mode::Title);
    assert_eq!(message(&mut app), None);
    assert_eq!(music(&mut app)[0].0, Music::Title);
    assert_eq!(*app.world().resource::<Score>(), Score { taken: 0, all });
    assert_eq!(stars_left(&mut app), all);
    assert_eq!(hero(&mut app).0, START);
    assert_eq!(text(&mut app, "Score"), None);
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
    // At 22050 samples a second: 16 bars of 3 beats at 84 beats a minute, and 16 bars of 4
    // beats at 100 beats a minute.
    let loops = [(Music::Title, 756_000), (Music::Level, 846_720)];
    for (music, samples) in loops {
        let bytes = std::fs::read(format!("{ASSETS}/{}", music.file())).expect("the file");
        let sound = Sound::decode(bytes).expect("the engine reads it");
        assert_eq!(sound.sample_rate(), 22050);
        let decoded = (sound.duration().as_secs_f64() * 22050.0).round() as u64;
        assert_eq!(decoded, samples, "{music:?}: no gap at the loop point");
    }
}
