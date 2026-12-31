//! The systems that write the input state from what the window reported (REQ-CORE-013).

use crate::player::play_input;
use crate::recorder::{outlasts_wait, record_input, StepsWait};
use crate::{Gamepads, InputActions, InputPlayer, InputRecorder, Keyboard, Mouse, Touches};
use vibe_core::ecs::{EventReader, OptionalRes, Res, ResMut, SystemOrder};
use vibe_core::{App, InputSource, Phase, Plugin, StartOfFrame, WindowInput, WindowReport};

/// Adds the input state to an app: the resources [`Keyboard`], [`Mouse`], [`Touches`],
/// [`Gamepads`] and [`InputActions`], and the systems of the phase `Input` that write the
/// first four in each frame.
///
/// It also adds [`InputPlayer`] and [`InputRecorder`], and their systems first in the phase
/// `Input`, before the clock, whose length of the frame they set while they play or record.
///
/// The state is the same for every system of the later phases of a frame. What holds for
/// one frame only, such as "pressed in this frame", is cleared when the next frame starts.
pub struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        let world = app.world_mut();
        world.init_resource::<Keyboard>();
        world.init_resource::<Mouse>();
        world.init_resource::<Touches>();
        world.init_resource::<Gamepads>();
        crate::gamepad_source::install(world);
        world.init_resource::<InputActions>();
        world.init_resource::<InputPlayer>();
        world.init_resource::<crate::live::Live>();
        world.insert_resource(vibe_core::InputRoute(crate::live::route));
        world.init_resource::<InputRecorder>();
        app.add_system_in(
            Phase::Input,
            (crate::live::prepare, play_input, record_input)
                .chain()
                .before(StartOfFrame),
        );
        app.add_system_in(
            Phase::Input,
            (write_keyboard, write_mouse, write_touches, write_gamepads)
                .after(StartOfFrame)
                .in_group(WindowInput),
        );
    }

    fn name(&self) -> &'static str {
        "InputPlugin"
    }
}

fn write_keyboard(mut keyboard: ResMut<Keyboard>, mut reports: EventReader<WindowReport>) {
    keyboard.clear_just_states();
    for report in reports.read() {
        match *report {
            WindowReport::Key { key, pressed } => keyboard.process_key_event(key, pressed),
            WindowReport::Focused(false) => keyboard.release_all(),
            _ => {}
        }
    }
}

fn write_mouse(mut mouse: ResMut<Mouse>, mut reports: EventReader<WindowReport>) {
    mouse.clear_frame_state();
    for report in reports.read() {
        match *report {
            WindowReport::PointerMoved { x, y } => mouse.process_motion(x, y),
            WindowReport::PointerEntered | WindowReport::PointerLeft => {
                mouse.process_enter_or_leave();
            }
            WindowReport::RawMotion { x, y } => mouse.process_raw_motion(x, y),
            WindowReport::MouseButton { button, pressed } => mouse.process_button(button, pressed),
            WindowReport::Scrolled { x, y, .. } => mouse.process_scroll(x, y),
            WindowReport::Focused(false) => mouse.release_all(),
            _ => {}
        }
    }
}

fn write_touches(mut touches: ResMut<Touches>, mut reports: EventReader<WindowReport>) {
    touches.clear_frame_state();
    for report in reports.read() {
        match *report {
            WindowReport::Touch { id, x, y, phase } => touches.process_touch(id, (x, y), phase),
            WindowReport::Focused(false) => touches.release_all(),
            _ => {}
        }
    }
}

fn write_gamepads(
    mut pads: ResMut<Gamepads>,
    source: Res<InputSource>,
    wait: OptionalRes<StepsWait>,
    mut reports: EventReader<WindowReport>,
) {
    let waits = wait.get().is_some();
    pads.start_frame(*source, waits);
    // What a recording leaves out of a wait does not reach the game either.
    for report in reports.read().filter(|r| !waits || outlasts_wait(r)) {
        match *report {
            WindowReport::Gamepad { pad, change } => pads.process(pad, change),
            WindowReport::Focused(false) => pads.let_go(),
            // What was held without the focus counts again, as far as the reader knows it.
            WindowReport::Focused(true) => pads.ask(),
            _ => {}
        }
    }
}
