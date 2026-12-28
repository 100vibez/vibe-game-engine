//! A driver that follows the right lane of the road: for a film, for a test, and for
//! somebody who wants to look and not drive.

use glam::DVec3;
use vibe_engine::assets::road::Road;

use crate::car::GRIP;
use crate::driving::{Controls, Turning};

/// The lane that it drives in: metres to the right of the middle of the road.
pub const LANE: f64 = 1.65;
/// The speed that it does not pass, in m/s: 100 km/h.
pub const CRUISE: f64 = 27.8;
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

/// A driver for a road.
#[derive(Debug, Clone, Copy)]
pub struct Autopilot<'a> {
    /// The road that it follows.
    pub road: &'a Road,
    /// The station at which it stops the car.
    pub end: f64,
}

impl Autopilot<'_> {
    /// What the driver does at a place: `station` is where the car is on the road, `nose`
    /// the place of its origin and where its nose points, `speed` its speed in m/s.
    #[must_use]
    pub fn controls(&self, station: f64, nose: (DVec3, DVec3), speed: f32) -> Controls {
        let (place, forward) = nose;
        // Towards a point of its lane that is further ahead the faster the car goes.
        let ahead = self.road.frame(station + 6.0 + 0.5 * f64::from(speed));
        let aim = ahead.centre + ahead.right * LANE - place;
        let left = DVec3::Y.cross(forward);
        let (along, aside) = (aim.dot(forward), aim.dot(left));
        // The circle through the car and the point, that leaves the car along its nose.
        let bend = (2.0 * aside / (along * along + aside * aside).max(1.0)) as f32;
        let full = Turning::steered(1.0, speed).bend;
        let over = (f64::from(speed) - self.fastest(station)) as f32;
        Controls {
            steer: (bend / full).clamp(-1.0, 1.0),
            throttle: (-over * 0.5).clamp(0.0, 1.0),
            brake: (over * 2.0).clamp(0.0, 1.0) * BRAKE,
        }
    }

    /// The speed that the car may have now, in m/s, so that it still slows down for every
    /// bend within its sight, and stops at the end.
    fn fastest(&self, station: f64) -> f64 {
        let (sight, step) = SIGHT;
        let grip = CARE * f64::from(GRIP.0);
        // The square of the speed that braking takes away on the way to a place.
        let (mut fastest, mut room, mut way) = (CRUISE * CRUISE, 0.0, 0.0);
        let mut before = self.road.frame(station);
        while way <= sight {
            let after = self.road.frame(station + way + step);
            let turn = (after.forward - before.forward) / step;
            let crest = -turn.dot(before.up);
            let aside = (turn + before.up * crest).length();
            let in_bend = grip * EARTH / (aside + grip * crest).max(1.0e-6);
            fastest = fastest.min(in_bend + room);
            if station + way >= self.end {
                fastest = fastest.min(room);
            }
            room += 2.0 * (BRAKING + EARTH * before.forward.y).max(1.0) * step;
            way += step;
            before = after;
        }
        fastest.sqrt()
    }
}
