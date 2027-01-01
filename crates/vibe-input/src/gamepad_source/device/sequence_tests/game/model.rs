//! What a game has to know of the machine, from what happened and from the requirement
//! (REQ-INPUT-021, criteria 1, 2, 4, 5 and 6), and never from what it reads.

use super::super::machine::IDS;
use super::super::Op::{self, *};
use super::{Game, Read};

/// What the game knows of a gamepad of the machine, as the requirement has it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Known {
    /// Whether South counts as down: pressed anew, and not let go of by anything after it.
    south: bool,
    /// Whether it went down in this frame, and up.
    is_new: bool,
    is_up: bool,
    /// The first step after a wait tells that it went up.
    owes_up: bool,
    /// Whether the trigger was pulled in this frame, after every border in it.
    is_heard: bool,
}

impl Known {
    fn let_go(&mut self) {
        self.is_up |= std::mem::take(&mut self.south);
    }
}

impl Game {
    /// Takes what happened since the last frame into the model.
    pub(super) fn follow(&mut self, since: Vec<(Option<u32>, Op)>, waits: bool) {
        let played = self.played.take();
        let is_first = !std::mem::replace(&mut self.waited, waits);
        for pad in &mut self.pads {
            (pad.is_new, pad.is_up, pad.is_heard) = (false, false, false);
            if played.is_some() || self.begins || self.enters {
                *pad = Known::default();
            }
            if waits && is_first {
                // Let go of for the wait, which the first step after it tells.
                pad.owes_up |= std::mem::take(&mut pad.south);
            } else if !waits {
                pad.is_up = std::mem::take(&mut pad.owes_up);
            }
        }
        if played.is_some() || self.begins {
            self.used = None;
        }
        if played.is_some() || self.begins || self.enters {
            self.free = 0;
        }
        for (during, op) in since {
            // What is done while a recording plays is not for the game after it.
            let counts = !waits && (played.is_none() || during != played);
            self.note(op, counts);
        }
        self.free += 1;
        if waits || !self.focused {
            self.free = 0;
        }
    }

    fn note(&mut self, op: Op, counts: bool) {
        match op {
            Press(index) if counts => {
                (self.pads[index].south, self.pads[index].is_new) = (true, true);
                self.used = Some(index);
            }
            Pull(index) if counts => (self.pads[index].is_heard, self.used) = (true, Some(index)),
            Release(index) => self.pads[index].let_go(),
            Remove(index) => {
                self.pads[index] = Known::default();
                self.used = self.used.filter(|&used| used != index);
            }
            Focus(false) => {
                for pad in &mut self.pads {
                    pad.let_go();
                    pad.is_heard = false;
                }
                self.free = 0;
            }
            _ => {}
        }
    }

    /// What the game has to read of the machine, when no recording plays. A stick or a trigger that
    /// is held through a border counts again by the next step: in the frame of the border, or with
    /// `is_late` in the one after it.
    pub(super) fn known(&self, is_late: bool) -> Read {
        let there: Vec<usize> = (0..2).filter(|&index| self.pad(index).is_there).collect();
        let of = |&index: &usize| {
            let pad = self.pads[index];
            let counts = match self.free {
                0 => false,
                1 => pad.is_heard || !is_late,
                _ => true,
            };
            let trigger = if counts { self.pad(index).trigger } else { 0.0 };
            (IDS[index], trigger, pad.south, pad.is_new, pad.is_up)
        };
        let pads: Vec<_> = there.iter().map(of).collect();
        let held = pads.iter().find(|pad| pad.1 != 0.0).or(pads.first());
        let used = self.used.map(|index| IDS[index]);
        Read {
            in_hand: used.or(held.map(|pad| pad.0)),
            pads,
        }
    }
}
