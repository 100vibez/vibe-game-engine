//! Scenes of the rays that arrive one soon after another (ADR-0140, amendment of 2026-12-20).
//!
//! A first arrival begins anew, with a transition. An arrival that comes at most
//! [`QUIET`] frames after the one before is followed as a change of the light: the probes
//! keep their history and the rays read them. While the probes follow, they begin anew once
//! from the first probe, when the arrivals stopped for [`QUIET`] frames or [`BOUND`] frames
//! passed since the last beginning anew, and no transition runs.

use super::transition::{FIRST_STAGE, TRANSITION_FRAMES};

/// Frames after an arrival within which the next one is followed, the length of the first
/// stage of a transition.
pub(crate) const QUIET: u32 = FIRST_STAGE;
/// Frames after a beginning anew after which following probes begin anew, while arrivals
/// still come: the length of a whole transition.
pub(crate) const BOUND: u32 = TRANSITION_FRAMES;

/// What the arrivals of a frame ask of the probes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arrival {
    /// As without the amendment: a first arrival, a change of the volumes, or neither.
    AsDecided,
    /// A following arrival: the probes follow it as a change of the light.
    Follow,
    /// The probes begin anew once, from the first probe, with a transition.
    BeginOnce,
}

/// The arrivals that the pass keeps.
#[derive(Debug, Clone, Default)]
pub(crate) struct Arrivals {
    /// Whether a scene arrived since the scene had surfaces.
    seen: bool,
    /// Frames since the last arrival.
    quiet: u32,
    /// Frames since the last beginning anew of an arrival, a change of the volumes or
    /// [`Arrival::BeginOnce`].
    since_beginning: u32,
    /// Whether the probes followed arrivals and still have to begin anew.
    following: bool,
}

impl Arrivals {
    /// Goes on by one frame. `scene` and `volumes` are whether a scene of the rays arrived
    /// and the volumes changed in it, `transition` whether a transition runs.
    pub fn next_frame(&mut self, scene: bool, volumes: bool, transition: bool) -> Arrival {
        self.quiet = self.quiet.saturating_add(1);
        self.since_beginning = self.since_beginning.saturating_add(1);
        if scene {
            let follows = self.seen && self.quiet <= QUIET;
            self.seen = true;
            self.quiet = 0;
            if !follows || volumes {
                return self.as_decided();
            }
            self.following = true;
        } else if volumes {
            return self.as_decided();
        }
        let due = self.quiet >= QUIET || self.since_beginning >= BOUND;
        if self.following && due && !transition {
            // An arrival in this frame is covered by the beginning.
            self.following = false;
            self.since_beginning = 0;
            return Arrival::BeginOnce;
        }
        if scene {
            Arrival::Follow
        } else {
            Arrival::AsDecided
        }
    }

    /// The probes begin anew as decided, and do not follow any more.
    fn as_decided(&mut self) -> Arrival {
        self.since_beginning = 0;
        self.following = false;
        Arrival::AsDecided
    }

    /// Whether the probes follow arrivals and still have to begin anew.
    #[must_use]
    pub fn following(&self) -> bool {
        self.following
    }

    /// Forgets the arrivals, as when the scene has no surfaces any more.
    pub fn forget(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests;
