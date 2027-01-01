//! The game itself without a window, with a gamepad in somebody's hands, on the first 420 m,
//! which need no pack. What the gamepad reports is what the window loop would hand over.

use copper_cut::chase::Chase;
use copper_cut::flow::Stage;
use copper_cut::keyed::Keyed;
use vibe_engine::input::{GamepadAxis, GamepadButton, GamepadChange};
use vibe_engine::prelude::*;

/// Moves a stick or a trigger, and leaves it there.
fn hold(game: &mut Keyed, axis: GamepadAxis, value: f32) {
    game.pad(GamepadChange::Axis { axis, value });
}

/// Presses a button for one frame.
fn tap(game: &mut Keyed, button: GamepadButton) {
    for pressed in [true, false] {
        game.pad(GamepadChange::Button { button, pressed });
        game.frame();
    }
}

fn wait(game: &mut Keyed, frames: u32) {
    for _ in 0..frames {
        game.frame();
    }
}

/// The game with a gamepad, `frames` after the word to go.
fn driving(frames: u32) -> Keyed {
    let mut game = Keyed::at_the_title().expect("the car stands on the road");
    game.pad(GamepadChange::Connected);
    game.frame();
    tap(&mut game, GamepadButton::South);
    assert_eq!(game.flow().stage, Stage::Countdown);
    hold(&mut game, GamepadAxis::RightTrigger, 1.0);
    while game.flow().stage == Stage::Countdown {
        game.frame();
    }
    wait(&mut game, frames);
    game
}

/// Every text on the screen, one under the other.
fn texts(game: &mut Keyed) -> String {
    let world = game.app.world_mut();
    let mut texts = world.query::<&TextOnScreen>();
    let texts: Vec<String> = texts.iter(world).map(|text| text.text.clone()).collect();
    texts.join("\n")
}

#[test]
fn half_a_trigger_gives_half_the_throttle_and_the_brake_stops_the_car() {
    let mut game = driving(120);
    let fast = game.driven().speed;
    assert!(fast * 3.6 > 30.0, "{fast} m/s two seconds after the start");

    // Half of the way behind the dead zone of 0.05.
    hold(&mut game, GamepadAxis::RightTrigger, 0.525);
    game.frame();
    let throttle = game.keys().controls.throttle;
    assert!((throttle - 0.5).abs() < 1e-4, "{throttle}");

    hold(&mut game, GamepadAxis::RightTrigger, 0.0);
    hold(&mut game, GamepadAxis::LeftTrigger, 1.0);
    wait(&mut game, 60);
    let slow = game.driven().speed;
    assert!(
        slow < fast - 5.0,
        "{fast} m/s, a second of brake later {slow}"
    );
}

#[test]
fn the_stick_steers_by_degrees_and_a_key_still_does() {
    let mut game = driving(60);
    let mut asked = |stick: f32| {
        hold(&mut game, GamepadAxis::LeftStickX, stick);
        game.frame();
        game.keys().controls.steer
    };
    let (little, half, still) = (asked(-0.4), asked(-0.7), asked(0.05));
    assert!(0.0 < little && little < half, "left: {little}, {half}");
    assert_eq!(still, 0.0, "a stick that nobody touches");
    assert!(asked(0.7) < 0.0, "right");

    asked(0.0);
    game.press(KeyCode::A, true);
    wait(&mut game, 10);
    assert!(game.keys().controls.steer > 0.0, "the key A");
}

#[test]
fn a_button_each_for_the_pause_the_view_the_road_and_the_start() {
    let mut game = driving(120);
    tap(&mut game, GamepadButton::Start);
    assert!(game.flow().is_paused);
    let stands = game.body().0.position;
    wait(&mut game, 60);
    assert_eq!(game.body().0.position, stands);
    tap(&mut game, GamepadButton::South);
    assert!(!game.flow().is_paused);

    let view = |game: &Keyed| game.app.world().resource::<Chase>().view();
    let before = view(&game);
    tap(&mut game, GamepadButton::North);
    assert_eq!(view(&game), before.on(1));

    let (place, speed) = (game.driven().station, game.driven().speed);
    assert!(speed > 5.0);
    hold(&mut game, GamepadAxis::RightTrigger, 0.0);
    tap(&mut game, GamepadButton::East);
    wait(&mut game, 5);
    let back = game.driven();
    assert!(back.speed < 2.0 && back.station < place + 1.0, "{back:?}");

    tap(&mut game, GamepadButton::Select);
    assert_eq!(game.flow().stage, Stage::Countdown);
}

/// The car is put back a little over the road and falls on it. In a pause the wheels stay as
/// they are, so one that is in the air carries nothing until the drive goes on.
#[test]
fn a_pause_with_a_wheel_in_the_air_ends_when_it_is_asked_to() {
    let mut game = driving(120);
    let mut in_the_air = 0;
    for frames in 0..12 {
        tap(&mut game, GamepadButton::East);
        wait(&mut game, frames);
        tap(&mut game, GamepadButton::Start);
        assert!(game.flow().is_paused, "{frames} frames after the way back");
        wait(&mut game, 60);
        in_the_air += u32::from(game.driven().loads[0] <= 0.0);
        tap(&mut game, GamepadButton::South);
        assert!(!game.flow().is_paused, "{frames} frames after the way back");
        wait(&mut game, 60);
    }
    assert!(in_the_air > 0, "no pause had the first wheel in the air");
}

#[test]
fn a_trigger_or_the_stick_takes_the_car_back_from_the_program() {
    let mut game = driving(120);
    let axes = [
        (GamepadAxis::LeftTrigger, 1.0),
        (GamepadAxis::RightTrigger, 0.5),
        (GamepadAxis::LeftStickX, -0.5),
    ];
    for (axis, value) in axes {
        // What is held already when the program is asked to drive takes nothing back.
        hold(&mut game, axis, value);
        game.frame();
        for pressed in [true, false] {
            game.press(KeyCode::P, pressed);
            game.frame();
        }
        wait(&mut game, 10);
        assert!(game.keys().autopilot, "{axis:?} was held before");
        hold(&mut game, axis, 0.0);
        wait(&mut game, 2);
        assert!(game.keys().autopilot, "{axis:?} is let go");
        hold(&mut game, axis, value);
        game.frame();
        assert!(!game.keys().autopilot, "{axis:?} is moved");
        hold(&mut game, axis, 0.0);
        game.frame();
    }
}

#[test]
fn the_start_button_starts_at_the_title() {
    let mut game = Keyed::at_the_title().expect("the car stands on the road");
    tap(&mut game, GamepadButton::Start);
    assert_eq!(game.flow().stage, Stage::Countdown);
    assert!(!game.flow().is_paused);
}

#[test]
fn the_texts_name_the_buttons_while_a_gamepad_is_there_and_the_keys_else() {
    let mut game = Keyed::at_the_title().expect("the car stands on the road");
    assert!(texts(&mut game).contains("W  throttle"));
    game.pad(GamepadChange::Connected);
    game.frame();
    let shown = texts(&mut game);
    assert!(shown.contains("Right trigger  throttle") && !shown.contains("W  throttle"));

    tap(&mut game, GamepadButton::South);
    tap(&mut game, GamepadButton::Start);
    assert!(texts(&mut game).contains("A or cross  go on"));
    game.pad(GamepadChange::Removed);
    game.frame();
    assert!(texts(&mut game).contains("Enter  go on"), "taken out");
}

/// The game opens the gamepads of the machine in its first frame with a window. The tests, the
/// stills and the films have none, and must not: on some systems a question to the player
/// could come of it. The library starts a thread of this name when it opens.
#[cfg(target_os = "linux")]
#[test]
fn without_a_window_no_gamepad_of_the_machine_is_opened() {
    let mut game = driving(30);
    wait(&mut game, 30);
    let tasks = std::fs::read_dir("/proc/self/task").expect("the threads of this program");
    let names: Vec<String> = tasks
        .filter_map(|task| std::fs::read_to_string(task.ok()?.path().join("comm")).ok())
        .collect();
    assert!(!names.is_empty());
    assert!(
        !names.iter().any(|name| name.trim() == "gilrs"),
        "{names:?}"
    );
}
