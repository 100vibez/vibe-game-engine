//! How much a cell counts while it comes and goes (ADR-0184): by the same step in each frame as a
//! probe that comes into use.

/// What the clock of the cells goes on by while a cell comes or goes.
pub const WHOLE_SHARE: u32 = 1024;
/// The bits of a time in a row of the table.
const TIME_MASK: u32 = (1 << 24) - 1;
/// The bits of a level in a row.
const LEVEL_BITS: u32 = 4;

/// Whether a cell counts, or comes, or goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fade {
    /// Its probes have not measured enough yet. It does not count.
    Waiting,
    /// It counts more in each frame since a time.
    Coming(u32),
    /// It counts fully.
    Whole,
    /// It counts less in each frame until a time.
    Leaving(u32),
}

/// The clock that goes on by `step`.
pub fn later(clock: u32, step: u32) -> u32 {
    clock.wrapping_add(step) & TIME_MASK
}

impl Fade {
    /// How much it counts, of [`WHOLE_SHARE`]. The shaders have the same (`surface_share`).
    pub fn share(self, clock: u32) -> u32 {
        match self {
            Self::Waiting => 0,
            Self::Whole => WHOLE_SHARE,
            Self::Coming(since) => (clock.wrapping_sub(since) & TIME_MASK).min(WHOLE_SHARE),
            Self::Leaving(until) => {
                let left = until.wrapping_sub(clock) & TIME_MASK;
                if left > TIME_MASK / 2 {
                    return 0;
                }
                left.min(WHOLE_SHARE)
            }
        }
    }

    /// It comes from now on, from what it counts already.
    pub fn come(self, clock: u32) -> Self {
        Self::Coming(clock.wrapping_sub(self.share(clock)) & TIME_MASK)
    }

    /// It goes from now on.
    pub fn leave(self, clock: u32) -> Self {
        Self::Leaving(later(clock, self.share(clock)))
    }

    /// The number of a row for a cell of `level`. `leads_on` is whether narrower ones are in its
    /// place, and `of_room` whether it has the width for its room.
    pub fn state(self, level: u32, leads_on: bool, of_room: bool) -> u32 {
        let (kind, time) = match self {
            Self::Whole => (0, 0),
            Self::Coming(since) => (1, since),
            Self::Leaving(until) => (2, until),
            Self::Waiting => (3, 0),
        };
        let marks = u32::from(leads_on) | u32::from(of_room) << 1;
        level | kind << LEVEL_BITS | marks << (LEVEL_BITS + 2) | time << (LEVEL_BITS + 4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_that_turns_back_goes_on_from_what_it_counts() {
        // Also where the clock starts again from 0.
        for start in [0, 5000, TIME_MASK - 300] {
            let mut clock = start;
            let mut fade = Fade::Waiting.come(clock);
            let mut before = 0;
            for frame in 0..200 {
                fade = match frame {
                    20 | 100 => fade.leave(clock),
                    35 => fade.come(clock),
                    _ => fade,
                };
                let share = fade.share(clock);
                assert!(share.abs_diff(before) <= 34, "frame {frame} from {start}");
                before = share;
                clock = later(clock, 34);
            }
            assert_eq!(before, 0);
        }
    }
}
