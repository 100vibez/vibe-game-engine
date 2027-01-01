//! The library that reads the devices, and what its events are for the engine. The only file
//! that names it (ADR-0238).

use std::sync::Mutex;
use std::time::{Duration, Instant};

use gilrs::ev::filter::axis_dpad_to_button;
use gilrs::{
    Axis, Button, Error, EventType, Filter, GamepadId, Gilrs, GilrsBuilder, MappingSource,
};
use vibe_core::{GamepadAxis, GamepadButton, GamepadChange, InputPoll, WindowReport, World};

use crate::{Gamepads, InputPlayer, InputRecorder};

/// The library, from the first time that a window asks. The lock is never waited for: it
/// makes a resource of what must not be read from two threads at once.
#[derive(Default)]
enum Reader {
    #[default]
    Closed,
    Open {
        device: Box<Mutex<dyn Device>>,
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

/// What is asked of the library in a frame. The tests answer it without a device.
trait Device: Send {
    /// What happened since the last time.
    fn changes(&mut self) -> Vec<WindowReport>;
    /// Every gamepad that is connected, and how its sticks and triggers stand. Not its
    /// buttons: as for a key, one that is held counts when it is pressed anew.
    fn everything(&self) -> Vec<WindowReport>;
    /// Whether a gamepad is connected.
    fn is_there(&self) -> bool;
}

/// Whether the reader has to say everything in the next frame, and not only what changed.
fn has_to_say_all(world: &mut World) -> bool {
    let player = world.resource::<InputPlayer>();
    // While a recording plays, the devices are not heard, and the question stays open. One that
    // did not begin yet can still end before its first frame.
    if player.is_playing() && !player.is_starting() {
        return false;
    }
    let starts = world.resource::<InputRecorder>().is_starting();
    world.resource_mut::<Gamepads>().take_ask() || starts
}

/// What the gamepads did since the last time that the window asked.
fn poll(world: &mut World) -> Vec<WindowReport> {
    let says_all = has_to_say_all(world);
    let mut reader = world.resource_mut::<Reader>();
    if matches!(*reader, Reader::Closed) {
        *reader = open();
    }
    let Reader::Open { device, search } = &mut *reader else {
        return Vec::new();
    };
    let Ok(device) = device.get_mut() else {
        return Vec::new();
    };
    let mut reports = device.changes();
    // One that came or went since the last time was there too, also one that was found when
    // the library was opened and is gone at the first question.
    let is_there = device.is_there() || reports.iter().any(comes_or_goes);
    if search.ends_with_none(is_there, Instant::now()) {
        // A system that keeps a gamepad from the program does not say so to the library.
        log::info!(
            "No gamepad was found. One that is connected later is still noticed. If one is \
             connected now, the system may not let this program read it"
        );
    }
    if says_all {
        reports.extend(device.everything());
    }
    reports
}

fn comes_or_goes(report: &WindowReport) -> bool {
    let WindowReport::Gamepad { change, .. } = report else {
        return false;
    };
    matches!(change, GamepadChange::Connected | GamepadChange::Removed)
}

/// How often a program tried to open the library.
#[cfg(test)]
static OPENED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn open() -> Reader {
    #[cfg(test)]
    OPENED.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    // Its own dead zone is off: the game sets one, and a recording keeps the raw values.
    // Nothing here makes a gamepad shake, and that would have a thread that never rests.
    let builder = GilrsBuilder::new()
        .with_default_filters(false)
        .with_force_feedback(false)
        .set_update_state(false);
    match builder.build() {
        Ok(gilrs) => {
            // The library sends no event for a gamepad that was there before.
            for (id, gamepad) in gilrs.gamepads() {
                log_name(id, &gamepad);
            }
            Reader::Open {
                device: Box::new(Mutex::new(gilrs)),
                search: Search::Since(Instant::now()),
            }
        }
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

fn log_name(id: GamepadId, gamepad: &gilrs::Gamepad) {
    let how = match gamepad.mapping_source() {
        MappingSource::SdlMappings => "its buttons are in the table",
        _ => "not in the table, its buttons may lie elsewhere and its triggers be missing",
    };
    log::info!("Gamepad {id}: {}, {how}", gamepad.name());
}

impl Device for Gilrs {
    fn changes(&mut self) -> Vec<WindowReport> {
        let mut reports = Vec::new();
        while let Some(event) = self.next_event() {
            // Some gamepads give the cross as two axes.
            let Some(event) = Some(event).filter_ev(&axis_dpad_to_button, self) else {
                continue;
            };
            self.update(&event);
            if event.event == EventType::Connected {
                log_name(event.id, &self.gamepad(event.id));
            }
            let pad = usize::from(event.id) as u32;
            let change = change_of(event.event);
            reports.extend(change.map(|change| WindowReport::Gamepad { pad, change }));
        }
        reports
    }

    fn everything(&self) -> Vec<WindowReport> {
        let mut reports = Vec::new();
        for (id, gamepad) in self.gamepads() {
            let pad = usize::from(id) as u32;
            let stick = |axis| gamepad.axis_data(axis).map(|data| data.value());
            let trigger = |button| gamepad.button_data(button).map(|data| data.value());
            reports.extend(snapshot(pad, stick, trigger));
        }
        reports
    }

    fn is_there(&self) -> bool {
        self.gamepads().next().is_some()
    }
}

/// What is said of a gamepad that is there. What the library has no value of yet is left out.
fn snapshot(
    pad: u32,
    stick: impl Fn(Axis) -> Option<f32>,
    trigger: impl Fn(Button) -> Option<f32>,
) -> Vec<WindowReport> {
    let sticks = STICKS.map(|axis| stick_of(axis).zip(stick(axis)));
    let triggers = TRIGGERS.map(|button| trigger_of(button).zip(trigger(button)));
    let stands = sticks.into_iter().chain(triggers).flatten();
    std::iter::once(GamepadChange::Connected)
        .chain(stands.map(|(axis, value)| GamepadChange::Stands { axis, value }))
        .map(|change| WindowReport::Gamepad { pad, change })
        .collect()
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
mod sequence_tests;
#[cfg(test)]
mod tests;
