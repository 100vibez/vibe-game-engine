//! A driver that follows the right lane of the road: for a film, for a test, and for
//! somebody who wants to look and not drive.

use glam::DVec3;

use crate::car::GRIP;
use crate::driving::{Controls, Turning};
use crate::road::Course;

/// The lane that it drives in: metres to the right of the middle of the road.
pub const LANE: f64 = 1.65;
/// The speed of the proof run under which the driver stops the car, in m/s.
const STOPS: f64 = 0.5;
/// The speed that it does not pass, in m/s: 100 km/h.
pub const CRUISE: f64 = 27.8;
/// How far before the end of a route it stops the car, in metres: the nose stands well before a
/// barrier there.
const BEFORE_END: f64 = 12.0;
/// The part of the grip of the tyres that it plans its bends with.
const CARE: f64 = 0.7;
/// The braking that it plans with on level road, in m/s².
const BRAKING: f64 = 5.0;
/// How much of the brake it uses at most.
const BRAKE: f32 = 0.7;
/// How far ahead it looks for bends, in metres, and in which steps.
const SIGHT: (f64, f64) = (120.0, 2.0);
/// The pull of the earth, in m/s².
const EARTH: f64 = 9.81;

/// The speeds of the proof run of the design, in m/s at stations of the survey: what a
/// person aims for on the first drive. After 420 m the car is stopped on the straight.
pub const PROOF_RUN: [(f64, f64); 21] = [
    (2.5, 4.0),
    (24.0, 13.0),
    (40.0, 16.0),
    (70.0, 20.0),
    (90.0, 17.0),
    (114.0, 12.0),
    (122.0, 12.0),
    (160.0, 17.0),
    (190.0, 20.0),
    (224.0, 17.0),
    (260.0, 21.0),
    (288.0, 16.0),
    (304.0, 14.0),
    (312.0, 15.0),
    (333.0, 16.0),
    (355.0, 19.0),
    (385.0, 13.0),
    (400.0, 11.0),
    (420.0, 9.0),
    (445.0, 4.0),
    (452.0, 0.0),
];

/// The speed of the proof run at a station of the survey, in m/s.
#[must_use]
pub fn proof_speed(surveyed: f64) -> f64 {
    let last = PROOF_RUN.len() - 1;
    let at = surveyed.clamp(PROOF_RUN[0].0, PROOF_RUN[last].0);
    let after = PROOF_RUN.iter().position(|key| key.0 >= at);
    let after = after.unwrap_or(last).max(1);
    let (from, to) = (PROOF_RUN[after - 1], PROOF_RUN[after]);
    from.1 + (to.1 - from.1) * ((at - from.0) / (to.0 - from.0))
}

/// The speed at a station of the survey from which the car comes to rest before the end of a
/// route, in m/s: at most [`CRUISE`].
#[must_use]
pub fn pace_to(end: f64, surveyed: f64) -> f64 {
    let way = (end - BEFORE_END - surveyed).max(0.0);
    CRUISE.min((2.0 * BRAKING * way).sqrt())
}

/// A driver for a road.
#[derive(Clone, Copy)]
pub struct Autopilot<'a> {
    /// The road that it follows, with the stations of its survey.
    pub course: &'a Course,
    /// The line that it drives on: metres to the right of the middle of the road.
    pub lane: f64,
    /// A steady speed in m/s in the place of the speeds of the proof run.
    pub pace: Option<f64>,
}

impl<'a> Autopilot<'a> {
    /// The driver of the proof run in the right lane.
    #[must_use]
    pub fn proof_run(course: &'a Course) -> Self {
        Self {
            course,
            lane: LANE,
            pace: None,
        }
    }

    /// The driver of a route: as fast as its bends allow in the lane `lane`, and at rest a
    /// little before `end`, a station of the survey. The car is at `station` of the road.
    #[must_use]
    pub fn to_the_end(course: &'a Course, lane: f64, end: f64, station: f64) -> Self {
        Self {
            course,
            lane,
            pace: Some(pace_to(end, course.surveyed(station))),
        }
    }
}

impl Autopilot<'_> {
    /// What the driver does at a place: `station` is where the car is on the road, `nose`
    /// the place of its origin and where its nose points, `speed` its speed in m/s.
    #[must_use]
    pub fn controls(&self, station: f64, nose: (DVec3, DVec3), speed: f32) -> Controls {
        let (place, forward) = nose;
        // Towards a point of its lane that is further ahead the faster the car goes.
        let road = &self.course.road;
        let ahead = road.frame(station + 4.0 + 0.45 * f64::from(speed));
        let aim = ahead.centre + ahead.right * self.lane - place;
        let left = DVec3::Y.cross(forward);
        let (along, aside) = (aim.dot(forward), aim.dot(left));
        // The circle through the car and the point, that leaves the car along its nose.
        let bend = (2.0 * aside / (along * along + aside * aside).max(1.0)) as f32;
        let full = Turning::steered(1.0, speed).bend;
        // The speed of the proof run a little ahead, where the car is when it has answered.
        let surveyed = self.course.surveyed(station) + 0.4 * f64::from(speed);
        let wanted = self.pace.unwrap_or_else(|| proof_speed(surveyed));
        let wanted = wanted.min(self.fastest(station));
        let over = (f64::from(speed) - wanted) as f32;
        // At the end of the run, under a walking pace, it lets go of both pedals: the car
        // holds itself where it stands and the engine goes back to its idle. With a little
        // throttle against the hill it would crawl on.
        let stops = wanted < STOPS && speed < 1.0;
        let brake = (over * 0.6 - 0.15).clamp(0.0, 1.0) * BRAKE;
        Controls {
            steer: (bend / full).clamp(-1.0, 1.0),
            throttle: if stops {
                0.0
            } else {
                (-over * 0.6).clamp(0.0, 1.0)
            },
            // At a standstill the brake would drive backwards.
            brake: if speed < 0.6 { 0.0 } else { brake },
        }
    }

    /// The speed that the car may have now, in m/s, so that it still slows down for every
    /// bend within its sight.
    fn fastest(&self, station: f64) -> f64 {
        let (sight, step) = SIGHT;
        let grip = CARE * f64::from(GRIP.0);
        // The square of the speed that braking takes away on the way to a place.
        let (mut fastest, mut room, mut way) = (CRUISE * CRUISE, 0.0, 0.0);
        let road = &self.course.road;
        let mut before = road.frame(station);
        while way <= sight {
            let after = road.frame(station + way + step);
            let turn = (after.forward - before.forward) / step;
            let crest = -turn.dot(before.up);
            let aside = (turn + before.up * crest).length();
            let in_bend = grip * EARTH / (aside + grip * crest).max(1.0e-6);
            fastest = fastest.min(in_bend + room);
            room += 2.0 * (BRAKING + EARTH * before.forward.y).max(1.0) * step;
            way += step;
            before = after;
        }
        fastest.sqrt()
    }
}
