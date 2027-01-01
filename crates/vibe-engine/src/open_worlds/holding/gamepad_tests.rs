//! What the first picture of a game does to a gamepad, and to a recording of it.

use vibe_core::{App, GamepadButton, GamepadChange, WindowReport};
use vibe_input::{Gamepad, Gamepads, InputPlayer, InputRecorder, StepsWait};

use super::begin_first;
use super::tests::{game, pad, say, SOUTH};

/// Whether the button of gamepad 0 is down, and was let go of in this frame.
fn south_of(app: &App) -> Option<(bool, bool)> {
    let (pads, south) = (app.world().resource::<Gamepads>(), GamepadButton::South);
    let pad = pads.get(0)?;
    Some((pad.pressed(south), pad.just_released(south)))
}

/// A button that is down when the first picture begins to be prepared, and is let go of during
/// that or not.
#[test]
fn req_input_021_the_first_picture_lets_go_of_a_gamepad_in_the_recording_too() {
    let released = GamepadChange::Button {
        button: GamepadButton::South,
        pressed: false,
    };
    for during in [None, Some(released)] {
        let mut app = game();
        app.world_mut().resource_mut::<InputRecorder>().start();
        pad(&mut app, SOUTH);
        app.update();
        let mut live = vec![south_of(&app)];
        begin_first(app.world_mut());
        app.update();
        if let Some(change) = during {
            pad(&mut app, change);
        }
        // Another one is pressed meanwhile, which counts nowhere.
        let press = WindowReport::Gamepad {
            pad: 1,
            change: SOUTH,
        };
        app.world_mut().send_event(press);
        say(&mut app, &[], None);
        app.update();
        assert!(!app.world().contains_resource::<StepsWait>());
        assert_eq!(
            south_of(&app),
            Some((false, false)),
            "nothing before a step"
        );
        for _ in 0..2 {
            app.update();
            live.push(south_of(&app));
        }
        let read = [(true, false), (false, true), (false, false)].map(Some);
        assert_eq!(live, read, "{during:?}");
        let pads = app.world().resource::<Gamepads>();
        assert_eq!(pads.in_hand().map(Gamepad::id), Some(0));

        // A game that prepares no picture reads the same.
        let recording = app.world_mut().resource_mut::<InputRecorder>().stop();
        let mut again = game();
        let mut player = again.world_mut().resource_mut::<InputPlayer>();
        player.play(recording);
        for expected in live {
            again.update();
            assert_eq!(south_of(&again), expected, "{during:?}");
        }
    }
}
