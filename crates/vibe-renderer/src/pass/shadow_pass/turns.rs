//! Which of the sun's shadow maps a frame draws anew (REQ-RND-176).
//!
//! A map is a costly part of a frame. When the camera moves, several maps can fall due in
//! one frame, and that frame takes much longer than its neighbours. Of the maps that are
//! due only because the camera has moved, a frame therefore draws one. The others keep what
//! they show and wait for their turn: a map is still right where it was drawn, it only ends
//! nearer in front of the camera, and from there on the next map is read.

use std::cmp::Reverse;

use crate::csm::MAX_CASCADES;

/// Part of its reach that the camera may move away from the centre of a map, or that the
/// reach may change by while the camera comes nearer to the scene or goes away from it
/// (`reach_scale`), before the map is drawn again. What is outside of the map is covered by
/// the next one.
const FREE_MOVE: f32 = 0.1;

/// The same part from which on a map does not wait any more: the camera has jumped, or it is
/// so fast that one map a frame is not enough.
const NO_WAIT: f32 = 0.3;

/// Whether a map has to be drawn anew.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Need {
    /// It shows what it should.
    Nothing,
    /// The camera has moved away from its centre. It has waited for so many frames.
    Turn(u32),
    /// It shows something wrong, or nothing yet.
    AtOnce,
}

impl Need {
    /// What a map needs from which the camera is `off` metres away and that has waited for
    /// `waited` frames.
    pub(super) fn of_move(off: f32, reach: f32, waited: u32) -> Self {
        if off > NO_WAIT * reach {
            Self::AtOnce
        } else if off > FREE_MOVE * reach {
            Self::Turn(waited)
        } else {
            Self::Nothing
        }
    }

    /// For how many frames the map has waited after a frame that does not draw it. One that is
    /// not due any more, since the camera has come back, begins anew.
    pub(super) fn waited_after(self) -> u32 {
        match self {
            Self::Turn(waited) => waited + 1,
            Self::Nothing | Self::AtOnce => 0,
        }
    }
}

/// The maps that this frame draws anew: all that cannot wait. If there is none, the one that
/// has waited longest, and of those that have waited equally long the nearest.
pub(super) fn drawn(needs: &[Need; MAX_CASCADES]) -> [bool; MAX_CASCADES] {
    let at_once = needs.map(|need| need == Need::AtOnce);
    if at_once.contains(&true) {
        return at_once;
    }
    let waiting = needs
        .iter()
        .enumerate()
        .filter_map(|(map, need)| match need {
            Need::Turn(waited) => Some((map, *waited)),
            _ => None,
        });
    let next = waiting.max_by_key(|(map, waited)| (*waited, Reverse(*map)));
    std::array::from_fn(|map| next.is_some_and(|(chosen, _)| chosen == map))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::csm::CsmConfig;

    /// A camera that drives away from its maps.
    #[derive(Default)]
    struct Drive {
        off: [f32; MAX_CASCADES],
        waited: [u32; MAX_CASCADES],
        /// How often each map was drawn.
        times: [u32; MAX_CASCADES],
        /// The furthest that the camera was from the centre of a map, as a part of its reach.
        furthest: f32,
    }

    impl Drive {
        /// What a frame leaves of a map, which it has `drawn` or not.
        fn after(&mut self, map: usize, need: Need, drawn: bool) {
            if drawn {
                (self.off[map], self.waited[map]) = (0.0, 0);
                self.times[map] += 1;
            } else {
                self.waited[map] = need.waited_after();
            }
        }

        /// Drives on for a frame. Returns how many maps it drew.
        fn on(&mut self, step: f32, reaches: &[f32]) -> usize {
            self.off = self.off.map(|off| off + step);
            let needs: [Need; MAX_CASCADES] = std::array::from_fn(|map| {
                Need::of_move(self.off[map], reaches[map], self.waited[map])
            });
            let drawn = drawn(&needs);
            for map in 0..MAX_CASCADES {
                self.after(map, needs[map], drawn[map]);
                self.furthest = self.furthest.max(self.off[map] / reaches[map]);
            }
            drawn.iter().filter(|drawn| **drawn).count()
        }
    }

    /// Criterion 1: 28 m/s and 60 m/s at 60 frames a second, and 28 m/s at 30.
    #[test]
    fn req_rnd_176_one_map_a_frame_and_each_gets_its_turn() {
        for step in [28.0 / 60.0, 1.0, 28.0 / 30.0] {
            let (reaches, mut drive) = (CsmConfig::high().reaches(), Drive::default());
            let most = (0..600).map(|_| drive.on(step, &reaches)).max();
            let Drive {
                times, furthest, ..
            } = drive;
            println!("{step} m a frame: {times:?}, {furthest} of the reach away");
            assert_eq!(most, Some(1), "{step} m a frame");
            assert!(times.iter().all(|times| *times >= 10), "{times:?}");
            assert!(furthest <= NO_WAIT);
        }
    }

    #[test]
    fn req_rnd_176_the_one_that_has_waited_longest_comes_first() {
        use Need::{Nothing, Turn};
        let only = |map: usize| std::array::from_fn(|other| other == map);
        assert_eq!(drawn(&[Turn(0), Turn(0), Nothing, Turn(0)]), only(0));
        assert_eq!(drawn(&[Turn(0), Turn(1), Nothing, Turn(1)]), only(1));
        assert_eq!(drawn(&[Turn(0), Turn(1), Turn(4), Turn(2)]), only(2));
        assert_eq!(drawn(&[Nothing; MAX_CASCADES]), [false; MAX_CASCADES]);
    }

    /// A map that waited while the camera went away and came back does not go before one that
    /// has been due for longer.
    #[test]
    fn req_rnd_176_a_map_that_is_not_due_any_more_begins_anew() {
        let mut waited = 0;
        for (off, expected) in [(1.1, 1), (1.2, 2), (0.9, 0), (1.1, 1)] {
            waited = Need::of_move(off, 10.0, waited).waited_after();
            assert_eq!(waited, expected, "{off} m away");
        }
    }

    /// Criteria 3 and 4: what cannot wait is drawn, all of it, and the others wait then.
    #[test]
    fn req_rnd_176_what_cannot_wait_is_drawn_at_once() {
        use Need::{AtOnce, Nothing, Turn};
        let needs = [Turn(3), AtOnce, Nothing, AtOnce];
        assert_eq!(drawn(&needs), [false, true, false, true]);
        assert_eq!(Need::of_move(3.1, 10.0, 0), AtOnce);
        assert_eq!(Need::of_move(1.1, 10.0, 2), Turn(2));
        assert_eq!(Need::of_move(0.9, 10.0, 0), Nothing);
    }
}
