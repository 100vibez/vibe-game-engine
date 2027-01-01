//! A machine with two gamepads, behind the reader.

use std::sync::{Arc, Mutex};

use vibe_core::{GamepadAxis, GamepadChange, WindowReport};

use super::super::Device;

/// The numbers of the gamepads of the machine. The recording that plays has the first too.
pub(super) const IDS: [u32; 2] = [4, 9];

pub(super) fn report(pad: u32, change: GamepadChange) -> WindowReport {
    WindowReport::Gamepad { pad, change }
}

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Pad {
    pub(super) is_there: bool,
    pub(super) south: bool,
    pub(super) trigger: f32,
}

#[derive(Default)]
pub(super) struct Machine {
    pub(super) pads: [Pad; 2],
    /// What the reader did not ask for yet.
    pub(super) changes: Vec<WindowReport>,
}

pub(super) struct Library(pub(super) Arc<Mutex<Machine>>);

impl Device for Library {
    fn changes(&mut self) -> Vec<WindowReport> {
        std::mem::take(&mut self.0.lock().expect("one thread").changes)
    }

    fn everything(&self) -> Vec<WindowReport> {
        let axis = GamepadAxis::RightTrigger;
        let there = IDS.into_iter().zip(self.0.lock().expect("one thread").pads);
        let all = there.filter(|(_, pad)| pad.is_there).flat_map(|(id, pad)| {
            let value = pad.trigger;
            let stands = GamepadChange::Stands { axis, value };
            [report(id, GamepadChange::Connected), report(id, stands)]
        });
        all.collect()
    }

    fn is_there(&self) -> bool {
        let machine = self.0.lock().expect("one thread");
        machine.pads.iter().any(|pad| pad.is_there)
    }
}
