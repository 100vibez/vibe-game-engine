//! The sound of a drive that is played from the keys in a file: the game itself runs, without a
//! window, and the sound listens to it as it does in the window. It lies under the film of the
//! same keys from its first picture on.

use std::path::Path;
use std::sync::atomic::Ordering;

use vibe_engine::input::InputPlayer;

use super::run::{Run, RATE};
use super::{listens, Beside, Heard, Mixer};
use crate::keyed::Keyed;
use crate::route;

/// The frames of the sound in one frame of the game.
const PER_FRAME: u32 = RATE / 60;

/// Plays the keys in the file `keys`, and makes the sound from the seat or from behind the car,
/// whatever view the keys choose.
///
/// # Errors
///
/// When the game does not start or the keys cannot be read.
pub fn run_keys(keys: &Path, inside: bool) -> Result<Run, String> {
    let mut game = Keyed::at_the_title()?;
    let world = game.app.world_mut();
    let player = world.resource_mut::<InputPlayer>().play_file(keys);
    player.map_err(|error| format!("{}: {error}", keys.display()))?;
    Ok(sound_of(&mut game, inside, |game| {
        !game.app.world().resource::<InputPlayer>().has_ended()
    }))
}

/// The sound of the frames of a game for as long as `goes_on` says so before each of them.
fn sound_of(game: &mut Keyed, inside: bool, mut goes_on: impl FnMut(&mut Keyed) -> bool) -> Run {
    let beside = route::folder().map_or(Beside::FirstRoad, |pack| Beside::of_pack(&pack));
    let heard = Heard {
        beside,
        ..Heard::default()
    };
    let now = heard.now.clone();
    let mut mixer = Mixer::new(&now, RATE).over(heard.beside.bed());
    game.app.insert_resource(heard);
    listens(&mut game.app);
    let mut run = Run::default();
    while goes_on(game) {
        game.frame();
        now.inside.store(inside, Ordering::Relaxed);
        if run.frames.is_empty() {
            // The idle and the levels settle first, unheard.
            for _ in 0..RATE {
                mixer.frame(&now);
            }
        }
        run.frames.extend((0..PER_FRAME).map(|_| mixer.frame(&now)));
        run.stations.push(game.driven().station);
        run.slides.push(now.slide.get());
    }
    run
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_engine::prelude::KeyCode;

    #[test]
    fn a_drive_by_keys_is_heard_and_its_pause_is_not() {
        let mut game = Keyed::at_the_title().expect("the game");
        let mut frame = 0;
        // Enter, the countdown of three seconds, throttle, and the pause after nine.
        let run = sound_of(&mut game, false, |game| {
            match frame {
                60 => game.press(KeyCode::Enter, true),
                62 => game.press(KeyCode::Enter, false),
                270 => game.press(KeyCode::W, true),
                540 => game.press(KeyCode::Escape, true),
                _ => {}
            }
            frame += 1;
            frame <= 720
        });
        assert_eq!(run.frames.len(), 720 * PER_FRAME as usize);
        assert_eq!(run.stations.len(), 720);
        assert!(run.stations[539] > run.stations[0] + 5.0);
        let level = |second: usize| {
            let part = &run.frames[second * RATE as usize..(second + 1) * RATE as usize];
            let sum: f32 = part.iter().map(|frame| frame[0] * frame[0]).sum();
            10.0 * (sum / part.len() as f32 + 1.0e-12).log10()
        };
        let (stands, drives, paused) = (level(2), level(7), level(11));
        println!("stands {stands} drives {drives} paused {paused}");
        assert!(drives > stands + 6.0, "{stands} {drives}");
        assert!(paused < -80.0, "{paused}");
    }

    #[test]
    fn the_sound_hears_of_each_step_in_that_step() {
        let mut game = Keyed::at_the_title().expect("the game");
        let mut frame = 0;
        let mut late = 0;
        let mut turns = Vec::new();
        sound_of(&mut game, false, |game| {
            let world = game.app.world();
            let heard = world.resource::<Heard>().now.rpm.get();
            let is = world.resource::<crate::game::EngineNow>().rpm;
            if frame > 0 {
                late += u32::from(heard.to_bits() != is.to_bits());
                turns.push(is.to_bits());
            }
            match frame {
                1 => game.press(KeyCode::Enter, true),
                2 => game.press(KeyCode::Enter, false),
                3 => game.press(KeyCode::W, true),
                _ => {}
            }
            frame += 1;
            frame <= 360
        });
        turns.dedup();
        assert!(
            turns.len() > 60,
            "the engine turns alike in {}",
            turns.len()
        );
        assert_eq!(late, 0);
    }
}
