//! What a gamepad did counts by the focus that the window had then (REQ-INPUT-021).

use super::*;
use crate::{GamepadButton, GamepadChange};

/// Presses of a gamepad that its reader has not been asked for yet.
struct Waiting(Vec<WindowReport>);
crate::resource!(Waiting);

fn press(button: GamepadButton) -> WindowReport {
    let change = GamepadChange::Button {
        button,
        pressed: true,
    };
    WindowReport::Gamepad { pad: 0, change }
}

/// REQ-INPUT-021, criterion 5: no frame has to pass between the press and the focus.
#[test]
fn req_input_021_a_press_counts_by_the_focus_it_was_made_with() {
    let mut app = App::new();
    app.world_mut().insert_resource(Waiting(Vec::new()));
    app.world_mut().insert_resource(InputPoll(|world| {
        std::mem::take(&mut world.resource_mut::<Waiting>().0)
    }));
    let mut runner = AppRunner {
        app,
        window: None,
        window_initialized: false,
        keys: KeyReports::default(),
        gate: InputGate::default(),
    };
    let mut change_focus = |focused, button| {
        let world = runner.app.world_mut();
        world.resource_mut::<Waiting>().0.push(press(button));
        let before = world.event_count::<WindowReport>();
        runner.reported(WindowReport::Focused(focused));
        runner.poll();
        runner.app.world().event_count::<WindowReport>() - before
    };
    let lost = change_focus(false, GamepadButton::South);
    assert_eq!(lost, 2, "pressed with the focus");
    let got = change_focus(true, GamepadButton::East);
    assert_eq!(got, 1, "pressed in another program");
}
