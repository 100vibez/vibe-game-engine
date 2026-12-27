//! A driver that follows the middle of the track: for the film of a lap and for the time
//! of a clean lap. It uses the same controls as a person.

use glam::DVec3;
use vibe_engine::assets::road::Road;

use crate::driver::{tightest, DRIFT_HOLD};
use crate::driving::{Controls, Turning};
use crate::kart::DECK_GRIP;

/// The part of the grip of the tyres that it plans its bends with.
const CARE: f64 = 0.85;
/// The braking that it plans with on level road, in m/s². It brakes before a bend and not
/// in it, as a careful driver does: a tyre that turns has little left to brake with.
const BRAKING: f64 = 4.5;
/// How much of the brake it uses at most.
const BRAKE: f32 = 0.6;
/// How far ahead it looks for bends, in metres, and in which steps.
const SIGHT: (f64, f64) = (60.0, 2.0);
/// The pull of the earth, in m/s².
const EARTH: f64 = 9.81;

/// A driver for a road.
#[derive(Debug, Clone, Copy)]
pub struct Autopilot<'a> {
    /// The road that it follows.
    pub road: &'a Road,
    /// The stretches of the road in which it drifts, each from a station to a station. In
    /// these it plans its bends with the pull of a drift.
    pub drifts: &'a [(f64, f64)],
}

impl Autopilot<'_> {
    /// Whether it drifts at a station.
    fn drifts_at(&self, station: f64) -> bool {
        let station = station.rem_euclid(self.road.line.length());
        let is_in = |&(from, to): &(f64, f64)| (from..to).contains(&station);
        self.drifts.iter().any(is_in)
    }

    /// What the driver does at a place: `station` is where the kart is on the road, `nose`
    /// the place of its origin and where its nose points, `speed` its speed in m/s, and
    /// `drift` the side of the drift that it is in (0 for none).
    #[must_use]
    pub fn controls(&self, station: f64, nose: (DVec3, DVec3), speed: f32, drift: f32) -> Controls {
        let (place, forward) = nose;
        // Towards a point on the middle line that is further ahead the faster the kart goes.
        let ahead = 5.0 + 0.45 * f64::from(speed);
        let aim = self.road.frame(station + ahead).centre - place;
        let left = DVec3::Y.cross(forward);
        let (along, aside) = (aim.dot(forward), aim.dot(left));
        // The circle through the kart and the point, that leaves the kart along its nose.
        let bend = (2.0 * aside / (along * along + aside * aside).max(1.0)) as f32;
        let by_grip = (bend / Turning::steered(1.0, speed).bend).clamp(-1.0, 1.0);
        let in_drift = (bend / tightest(speed)).clamp(-1.0, 1.0);
        let over = (f64::from(speed) - self.fastest(station)) as f32;
        // The brake ends a drift: in one the driver only lets the throttle go, and it does
        // not ask for one while it still brakes for the bend.
        let brake = if drift == 0.0 {
            (over * 2.0).clamp(0.0, 1.0) * BRAKE
        } else {
            0.0
        };
        // The button goes down where the steering is far enough for a drift to begin.
        let begins = brake <= 0.0 && by_grip.abs() > 0.3;
        Controls {
            steer: if drift == 0.0 { by_grip } else { in_drift },
            throttle: (-over).clamp(0.0, 1.0),
            brake,
            drift: self.drifts_at(station) && (drift != 0.0 || begins),
        }
    }

    /// The speed that the kart may have now, in m/s, so that it still slows down for every
    /// bend within its sight.
    ///
    /// A bend holds the kart by the grip of its tyres. Where the road falls away over a
    /// crest the kart is lighter and the tyres hold less; in a dip they hold more. Downhill
    /// the brakes have less to slow the kart with.
    fn fastest(&self, station: f64) -> f64 {
        let (sight, step) = SIGHT;
        // The square of the speed that braking takes away on the way to a place.
        let (mut fastest, mut room, mut way) = (f64::MAX, 0.0, 0.0);
        let mut before = self.road.frame(station);
        while way <= sight {
            let after = self.road.frame(station + way + step);
            let grip = if self.drifts_at(station + way) {
                DRIFT_HOLD
            } else {
                DECK_GRIP
            };
            let grip = CARE * f64::from(grip);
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
