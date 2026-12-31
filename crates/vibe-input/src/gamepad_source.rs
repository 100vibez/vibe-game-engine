//! Reads the gamepads of the machine (REQ-INPUT-021). Nothing outside this file knows the
//! library that does it (ADR-0238).

/// Lets the window loop ask for what the gamepads did. A program without a window does not
/// ask, and opens no device.
#[cfg(target_arch = "wasm32")]
pub(crate) fn install(_: &mut vibe_core::World) {}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) use device::install;

#[cfg(not(target_arch = "wasm32"))]
mod device {
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    use gilrs::ev::filter::axis_dpad_to_button;
    use gilrs::{Axis, Button, Error, EventType, Filter, Gilrs, GilrsBuilder, MappingSource};
    use vibe_core::{
        GamepadAxis, GamepadButton, GamepadChange, InputPoll, InputSource, WindowReport, World,
    };

    use crate::{Gamepads, InputRecorder};

    /// The library, from the first frame with a window on. The lock is never waited for: it
    /// makes a resource of what must not be read from two threads at once.
    #[derive(Default)]
    enum Reader {
        #[default]
        Closed,
        Open {
            gilrs: Box<Mutex<Gilrs>>,
            search: Search,
        },
        /// It did not open, and is not tried again.
        Failed,
    }
    vibe_core::resource!(Reader);

    /// How long the systems may take to name a gamepad that was there before the game. macOS
    /// names them one by one, after the library is open.
    const SEARCH: Duration = Duration::from_secs(3);

    /// The first look for a gamepad.
    enum Search {
        Since(Instant),
        Over,
    }

    impl Search {
        /// Whether it ends now with nothing found. That is said once, and never after a gamepad
        /// was there.
        fn ends_with_none(&mut self, is_there: bool, now: Instant) -> bool {
            let Self::Since(begun) = *self else {
                return false;
            };
            let is_late = now.duration_since(begun) >= SEARCH;
            if is_there || is_late {
                *self = Self::Over;
            }
            is_late && !is_there
        }
    }

    /// As for the other targets.
    pub(crate) fn install(world: &mut World) {
        world.init_resource::<Reader>();
        world.insert_resource(InputPoll(poll));
    }

    /// What the gamepads did since the last frame.
    fn poll(world: &mut World) -> Vec<WindowReport> {
        // While a recording plays, the devices are not heard, and the question stays open.
        let plays = world.get_resource::<InputSource>() == Some(&InputSource::Recording);
        let starts = world.resource::<InputRecorder>().is_starting();
        let again = !plays && world.resource_mut::<Gamepads>().take_ask();
        let mut reader = world.resource_mut::<Reader>();
        if matches!(*reader, Reader::Closed) {
            *reader = open();
        }
        let Reader::Open { gilrs, search } = &mut *reader else {
            return Vec::new();
        };
        let Ok(gilrs) = gilrs.get_mut() else {
            return Vec::new();
        };
        let mut reports = changes(gilrs);
        let is_there = gilrs.gamepads().next().is_some();
        if search.ends_with_none(is_there, Instant::now()) {
            // A system that keeps a gamepad from the program does not say so to the library.
            log::info!(
                "No gamepad was found. One that is connected later is still noticed. If one is \
                 connected now, the system may not let this program read it"
            );
        }
        if again || starts {
            reports.extend(everything(gilrs));
        }
        reports
    }

    fn open() -> Reader {
        // Its own dead zone is off: the game sets one, and a recording keeps the raw values.
        // Nothing here makes a gamepad shake, and that would have a thread that never rests.
        let builder = GilrsBuilder::new()
            .with_default_filters(false)
            .with_force_feedback(false)
            .set_update_state(false);
        match builder.build() {
            Ok(gilrs) => Reader::Open {
                gilrs: Box::new(Mutex::new(gilrs)),
                search: Search::Since(Instant::now()),
            },
            Err(Error::NotImplemented(_)) => {
                log::info!("Gamepads are not read on this system");
                Reader::Failed
            }
            Err(error) => {
                log::warn!("Gamepads are not read: {error}");
                Reader::Failed
            }
        }
    }

    /// The events since the last frame.
    fn changes(gilrs: &mut Gilrs) -> Vec<WindowReport> {
        let mut reports = Vec::new();
        while let Some(event) = gilrs.next_event() {
            // Some gamepads give the cross as two axes.
            let Some(event) = Some(event).filter_ev(&axis_dpad_to_button, gilrs) else {
                continue;
            };
            gilrs.update(&event);
            let pad = usize::from(event.id) as u32;
            if event.event == EventType::Connected {
                let gamepad = gilrs.gamepad(event.id);
                let how = match gamepad.mapping_source() {
                    MappingSource::SdlMappings => "its buttons are in the table",
                    _ => "not in the table, its buttons may lie elsewhere",
                };
                log::info!("Gamepad {pad}: {}, {how}", gamepad.name());
            }
            if let Some(change) = change_of(event.event) {
                reports.push(WindowReport::Gamepad { pad, change });
            }
        }
        reports
    }

    /// Every gamepad that is connected, and how its sticks and triggers stand. Not its
    /// buttons: as for a key, one that is held counts when it is pressed anew.
    fn everything(gilrs: &Gilrs) -> Vec<WindowReport> {
        let mut reports = Vec::new();
        for (id, gamepad) in gilrs.gamepads() {
            let pad = usize::from(id) as u32;
            let mut say = |change| reports.push(WindowReport::Gamepad { pad, change });
            say(GamepadChange::Connected);
            let sticks = STICKS.map(|axis| {
                let value = gamepad.axis_data(axis).map(|data| data.value());
                stick_of(axis).zip(value)
            });
            let triggers = TRIGGERS.map(|button| {
                let value = gamepad.button_data(button).map(|data| data.value());
                trigger_of(button).zip(value)
            });
            for (axis, value) in sticks.into_iter().chain(triggers).flatten() {
                say(GamepadChange::Axis { axis, value });
            }
        }
        reports
    }

    /// What an event of the library is for the engine, if it is something.
    fn change_of(event: EventType) -> Option<GamepadChange> {
        Some(match event {
            EventType::Connected => GamepadChange::Connected,
            EventType::Disconnected => GamepadChange::Removed,
            EventType::ButtonPressed(button, _) => GamepadChange::Button {
                button: button_of(button)?,
                pressed: true,
            },
            EventType::ButtonReleased(button, _) => GamepadChange::Button {
                button: button_of(button)?,
                pressed: false,
            },
            // The library has the triggers among the buttons, with a value.
            EventType::ButtonChanged(button, value, _) => GamepadChange::Axis {
                axis: trigger_of(button)?,
                value,
            },
            EventType::AxisChanged(axis, value, _) => GamepadChange::Axis {
                axis: stick_of(axis)?,
                value,
            },
            _ => return None,
        })
    }

    /// The sticks and the triggers, as the library names them.
    const STICKS: [Axis; 4] = [
        Axis::LeftStickX,
        Axis::LeftStickY,
        Axis::RightStickX,
        Axis::RightStickY,
    ];
    const TRIGGERS: [Button; 2] = [Button::LeftTrigger2, Button::RightTrigger2];

    fn stick_of(axis: Axis) -> Option<GamepadAxis> {
        Some(match axis {
            Axis::LeftStickX => GamepadAxis::LeftStickX,
            Axis::LeftStickY => GamepadAxis::LeftStickY,
            Axis::RightStickX => GamepadAxis::RightStickX,
            Axis::RightStickY => GamepadAxis::RightStickY,
            _ => return None,
        })
    }

    fn trigger_of(button: Button) -> Option<GamepadAxis> {
        Some(match button {
            Button::LeftTrigger2 => GamepadAxis::LeftTrigger,
            Button::RightTrigger2 => GamepadAxis::RightTrigger,
            _ => return None,
        })
    }

    fn button_of(button: Button) -> Option<GamepadButton> {
        Some(match button {
            Button::South => GamepadButton::South,
            Button::East => GamepadButton::East,
            Button::West => GamepadButton::West,
            Button::North => GamepadButton::North,
            Button::LeftTrigger => GamepadButton::LeftShoulder,
            Button::RightTrigger => GamepadButton::RightShoulder,
            Button::Select => GamepadButton::Select,
            Button::Start => GamepadButton::Start,
            Button::Mode => GamepadButton::Guide,
            Button::LeftThumb => GamepadButton::LeftStick,
            Button::RightThumb => GamepadButton::RightStick,
            Button::DPadUp => GamepadButton::DPadUp,
            Button::DPadDown => GamepadButton::DPadDown,
            Button::DPadLeft => GamepadButton::DPadLeft,
            Button::DPadRight => GamepadButton::DPadRight,
            _ => return None,
        })
    }
    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn req_input_021_every_stick_and_trigger_of_the_engine_has_one_of_the_library() {
            let sticks = STICKS.into_iter().filter_map(stick_of);
            let all: Vec<GamepadAxis> = sticks
                .chain(TRIGGERS.into_iter().filter_map(trigger_of))
                .collect();
            assert_eq!(all, GamepadAxis::ALL);
        }

        /// The library calls the shoulder buttons triggers, and the triggers second triggers.
        #[test]
        fn req_input_021_a_shoulder_is_a_button_and_a_trigger_is_not() {
            assert_eq!(
                button_of(Button::RightTrigger),
                Some(GamepadButton::RightShoulder)
            );
            assert_eq!(trigger_of(Button::RightTrigger), None);
            assert_eq!(button_of(Button::RightTrigger2), None);
        }

        #[test]
        fn req_input_021_that_no_gamepad_was_found_is_said_once() {
            let begun = Instant::now();
            let late = begun + SEARCH;
            let mut search = Search::Since(begun);
            assert!(!search.ends_with_none(false, begun), "too early to know");
            assert!(search.ends_with_none(false, late));
            assert!(!search.ends_with_none(false, late + SEARCH), "twice");

            let mut search = Search::Since(begun);
            assert!(!search.ends_with_none(true, begun));
            assert!(!search.ends_with_none(false, late), "one was there");
        }

        #[test]
        fn req_input_021_a_program_without_a_window_opens_no_device() {
            let mut app = vibe_core::App::new();
            app.add_plugin(crate::InputPlugin);
            app.update();
            assert!(matches!(app.world().resource::<Reader>(), Reader::Closed));
        }
    }
}
