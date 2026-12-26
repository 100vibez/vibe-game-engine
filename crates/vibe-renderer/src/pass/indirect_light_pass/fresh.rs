//! How far the probes are after those of another scene were forgotten.

/// How far the probes are after those of another scene were forgotten (ADR-0140).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fresh {
    /// So many probes have been measured since the places of the probes changed last, in turn:
    /// not enough for each to be of use. Until the rays have the new scene there is no grid,
    /// and nothing is measured.
    Measuring(u32),
    /// Nothing is missing.
    Done,
}

/// How often each probe is measured until it is of use: it can be moved out of a wall five
/// times, and forgets each time what it measured (`MAX_MOVES`, `probe_update.wgsl`).
const ROUNDS_TO_USE: u32 = 6;

impl Fresh {
    /// Goes on by a frame that measures `measured` of `probes`. `moved` is whether the grid or
    /// the volumes are others than in the frame before.
    pub fn next_frame(&mut self, measured: u32, probes: u32, moved: bool) {
        let Self::Measuring(so_far) = self else {
            return;
        };
        let before = if moved { 0 } else { *so_far };
        *self = if before >= ROUNDS_TO_USE * probes {
            Self::Done
        } else {
            Self::Measuring(before + measured)
        };
    }
}
