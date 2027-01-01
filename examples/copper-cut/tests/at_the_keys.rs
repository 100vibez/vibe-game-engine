//! The game itself without a window, with somebody at its keys: the start, the pause and the
//! way back to the start, on the first 420 m, which need no pack.

use copper_cut::flow::Stage;
use copper_cut::keyed::Keyed;
use vibe_engine::input::GamepadChange;
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;

/// The game after Enter, with the throttle held from the first frame of the countdown.
fn counted_down() -> Keyed {
    let mut game = Keyed::at_the_title().expect("the car stands on the road");
    tap(&mut game, KeyCode::Enter);
    assert_eq!(game.flow().stage, Stage::Countdown);
    game.press(KeyCode::W, true);
    game
}

/// Presses a key for one frame.
fn tap(game: &mut Keyed, key: KeyCode) {
    game.press(key, true);
    game.frame();
    game.press(key, false);
    game.frame();
}

/// Lets the game go on for so many frames.
fn wait(game: &mut Keyed, frames: u32) {
    for _ in 0..frames {
        game.frame();
    }
}

#[test]
fn the_car_is_held_until_the_countdown_is_over_and_goes_then() {
    let mut game = counted_down();
    let stands = game.body().0.position;
    while game.flow().stage == Stage::Countdown {
        game.frame();
        let moved = game.body().0.position.distance(stands);
        assert!(moved < 0.01, "it moved {moved} m in the countdown");
    }
    wait(&mut game, 120);
    let speed = game.driven().speed * 3.6;
    assert!(speed > 30.0, "{speed} km/h two seconds after the start");
}

#[test]
fn a_pause_holds_the_car_and_the_clock() {
    let mut game = counted_down();
    wait(&mut game, 400);
    tap(&mut game, KeyCode::Escape);
    let (stands, clock) = (game.body().0.position, game.flow().time);
    assert!(clock > std::time::Duration::from_secs(2));
    wait(&mut game, 120);
    assert_eq!(game.body().0.position, stands);
    assert_eq!(game.flow().time, clock);
    tap(&mut game, KeyCode::Escape);
    wait(&mut game, 30);
    assert!(game.body().0.position.distance(stands) > 1.0);
}

/// The car is put back a little over the road and falls on it. In a pause the wheels stay as
/// they are, so one that is in the air carries nothing until the drive goes on.
#[test]
fn enter_ends_a_pause_with_a_wheel_in_the_air() {
    let mut game = counted_down();
    wait(&mut game, 400);
    let mut in_the_air = 0;
    for frames in 0..12 {
        tap(&mut game, KeyCode::R);
        wait(&mut game, frames);
        tap(&mut game, KeyCode::Escape);
        assert!(game.flow().is_paused, "{frames} frames after the way back");
        wait(&mut game, 60);
        in_the_air += u32::from(game.driven().loads[0] <= 0.0);
        tap(&mut game, KeyCode::Enter);
        assert!(!game.flow().is_paused, "{frames} frames after the way back");
        wait(&mut game, 60);
    }
    assert!(in_the_air > 0, "no pause had the first wheel in the air");
}

#[test]
fn backspace_puts_the_car_at_the_start_with_a_new_countdown() {
    let mut game = counted_down();
    let start = game.body().0.position;
    wait(&mut game, 400);
    assert!(game.body().0.position.distance(start) > 10.0);
    game.press(KeyCode::W, false);
    tap(&mut game, KeyCode::Backspace);
    assert_eq!(game.flow().stage, Stage::Countdown);
    wait(&mut game, 60);
    let away = game.body().0.position.distance(start);
    assert!(away < 0.2, "it stands {away} m from the start");
}

#[test]
fn enter_after_the_finish_drives_again_from_the_start() {
    let mut game = counted_down();
    let start = game.body().0.position;
    wait(&mut game, 200);
    // Put shortly before the finish, for a drive of the whole road takes a hand that steers.
    let finish = game.flow().finish();
    game.put_at(finish - 20.0);
    wait(&mut game, 240);
    assert_eq!(game.flow().stage, Stage::Finished);
    game.press(KeyCode::W, false);
    tap(&mut game, KeyCode::Enter);
    assert_eq!(game.flow().stage, Stage::Countdown);
    wait(&mut game, 60);
    let away = game.body().0.position.distance(start);
    assert!(away < 0.2, "it stands {away} m from the start");
}

/// The car can come to the finish with a wheel in the air, and Enter counts there too.
#[test]
fn enter_drives_again_with_a_wheel_in_the_air_at_the_finish() {
    let mut game = counted_down();
    wait(&mut game, 200);
    let finish = game.flow().finish();
    game.put_at(finish - 20.0);
    wait(&mut game, 240);
    assert_eq!(game.flow().stage, Stage::Finished);
    // A car that is put on the road is put a little over it.
    game.put_at(finish);
    let falls = (0..5).any(|_| {
        game.frame();
        game.driven().loads[0] <= 0.0
    });
    assert!(falls, "the first wheel stands on the road");
    tap(&mut game, KeyCode::Enter);
    assert_eq!(game.flow().stage, Stage::Countdown);
}

/// The program drives after P, until somebody presses a pedal or steers.
#[test]
fn a_fresh_key_of_the_driver_takes_the_car_back_from_the_program() {
    let mut game = counted_down();
    wait(&mut game, 400);
    for key in [
        KeyCode::S,
        KeyCode::W,
        KeyCode::A,
        KeyCode::D,
        KeyCode::ArrowDown,
        KeyCode::ArrowUp,
        KeyCode::ArrowLeft,
        KeyCode::ArrowRight,
    ] {
        // A key that is held already when the program is asked to drive takes nothing back.
        game.press(key, true);
        game.frame();
        tap(&mut game, KeyCode::P);
        wait(&mut game, 10);
        assert!(game.keys().autopilot, "{key:?} was held before");
        game.press(key, false);
        wait(&mut game, 2);
        assert!(game.keys().autopilot, "{key:?} is let go");
        game.press(key, true);
        game.frame();
        assert!(!game.keys().autopilot, "{key:?} is pressed");
        game.press(key, false);
        game.frame();
    }
}

#[test]
fn a_full_brake_stops_the_car_that_the_program_drives() {
    let mut game = counted_down();
    wait(&mut game, 300);
    game.press(KeyCode::W, false);
    tap(&mut game, KeyCode::P);
    wait(&mut game, 85);
    let fast = game.driven().speed;
    game.press(KeyCode::S, true);
    wait(&mut game, 25);
    let slow = game.driven().speed;
    assert!(slow < fast - 2.0, "{fast} m/s, then {slow}");
}

/// How far the widest text in the middle reaches to each side of it, by the width of a letter
/// of the engine's font, in a window of this height.
fn reach_at(game: &mut Keyed, height: u32) -> f32 {
    let width = height * 16 / 9;
    game.app.insert_resource(ScreenSize { width, height });
    game.frame();
    let world = game.app.world_mut();
    let mut texts = world.query::<&TextOnScreen>();
    let widths = texts.iter(world).map(|text| {
        let letters = text.text.chars().count() as f32;
        letters * text.look.size * 0.6 / 2.0
    });
    widths.fold(0.0, f32::max) / width as f32
}

#[test]
fn the_keys_of_the_title_fit_into_a_small_window_as_into_a_large_one() {
    let mut game = Keyed::at_the_title().expect("the car stands on the road");
    for has_pad in [false, true] {
        if has_pad {
            game.pad(GamepadChange::Connected);
        }
        for height in [540, 720, 1080, 2160] {
            let reach = reach_at(&mut game, height);
            let what = format!("{reach} at {height}, with a gamepad: {has_pad}");
            assert!((0.3..0.48).contains(&reach), "{what}");
        }
    }
}
