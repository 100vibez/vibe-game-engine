//! A road or a track as a line with a bank and a width (REQ-ASSET-037), its section swept
//! along it into triangles (REQ-ASSET-038), and its gates (REQ-ASSET-039).
//!
//! A road is given by its centre line and by numbers along it. Everything else is made
//! from these: where the road is at a station, which way is across it and up from it, and
//! where a point of the world is on it.

mod edge;
mod exact;
mod gates;
mod keys;
mod line;
mod section;
mod sweep;

use glam::{DMat3, DQuat, DVec3};

pub use edge::EdgePoints;
pub use gates::{Gates, Passed, Progress};
pub use keys::Keys;
pub use line::CentreLine;
pub use section::{Anchor, Band, Section, SectionPoint};
pub use sweep::{DrawnMesh, GroundMesh, SweepOptions, SweptRoad};

/// Why a centre line cannot be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RoadError {
    /// A line needs two points, and a closed one three.
    #[error("a centre line needs more than {0} points")]
    TooFewPoints(usize),
    /// A coordinate of a point is not a number.
    #[error("point {0} of the centre line is not a number")]
    NotANumber(usize),
    /// Two points in a row are at one place, so the line has no direction there.
    #[error("point {0} of the centre line is where the point before it is")]
    RepeatedPoint(usize),
}

/// A road: its centre line, and its bank and its width along it.
#[derive(Debug, Clone, PartialEq)]
pub struct Road {
    /// The centre line.
    pub line: CentreLine,
    /// The bank by station, in degrees. A positive bank lifts the right edge.
    pub bank: Keys,
    /// The width of the paved part by station, in metres, from edge to edge.
    pub width: Keys,
}

/// The road at one station: where its centre is, and its three directions there, each of
/// length one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadFrame {
    /// The centre of the road, in the world.
    pub centre: DVec3,
    /// Along the road, to higher stations.
    pub forward: DVec3,
    /// Across the road, to the right of forward, along its surface. Level without a bank.
    pub right: DVec3,
    /// Out of the surface of the road.
    pub up: DVec3,
}

impl RoadFrame {
    /// The same place with the up of the world as its up, and forward level: for what
    /// stands upright on a road that leans or climbs, as a pile under it. A road does not
    /// point straight up, so its forward has a level part.
    #[must_use]
    pub fn upright(&self) -> Self {
        let level = DVec3::new(self.forward.x, 0.0, self.forward.z);
        let forward = level / level.length();
        Self {
            centre: self.centre,
            forward,
            right: forward.cross(DVec3::Y),
            up: DVec3::Y,
        }
    }

    /// The turn that brings the axes of the engine onto the frame: +X onto right, +Y onto
    /// up and -Z onto forward. A model with its front along -Z that is given this turn
    /// faces along the road.
    #[must_use]
    pub fn turn(&self) -> DQuat {
        DQuat::from_mat3(&DMat3::from_cols(self.right, self.up, -self.forward))
    }
}

/// Where a point of the world is on a road.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadPlace {
    /// The station of the place on the centre line that is nearest to the point.
    pub station: f64,
    /// How far the point is to the right of the centre line, along the surface of the
    /// road, in metres. Negative to the left.
    pub right: f64,
    /// How far the point is over the surface of the road, in metres.
    pub height: f64,
}

impl Road {
    /// A road without a bank that has the same width everywhere.
    #[must_use]
    pub fn level(line: CentreLine, width: f64) -> Self {
        Self {
            line,
            bank: Keys::constant(0.0),
            width: Keys::constant(width),
        }
    }

    /// The bank at a station, in degrees.
    #[must_use]
    pub fn bank_at(&self, station: f64) -> f64 {
        self.key_at(&self.bank, station)
    }

    /// The width at a station, in metres.
    #[must_use]
    pub fn width_at(&self, station: f64) -> f64 {
        self.key_at(&self.width, station)
    }

    /// The road at a station.
    ///
    /// Forward is along the centre line. Right is level and across forward, and up
    /// completes the two; then the bank turns right and up about forward. A road does not
    /// point straight up, so the up of the world is always there to start from.
    #[must_use]
    pub fn frame(&self, station: f64) -> RoadFrame {
        let (centre, forward) = self.line.at(station);
        let level = forward.cross(DVec3::Y);
        let level = level / level.length();
        let over = level.cross(forward);
        let (sine, cosine) = exact::sin_cos(self.bank_at(station).to_radians());
        RoadFrame {
            centre,
            forward,
            right: level * cosine + over * sine,
            up: over * cosine - level * sine,
        }
    }

    /// Where a point of the world is on the road. `near` is a station that the point is
    /// known to be near, and how far along the road to look from there, in metres: see
    /// [`CentreLine::nearest`].
    #[must_use]
    pub fn place_of(&self, point: DVec3, near: Option<(f64, f64)>) -> RoadPlace {
        let station = self.line.nearest(point, near);
        let frame = self.frame(station);
        let away = point - frame.centre;
        RoadPlace {
            station,
            right: away.dot(frame.right),
            height: away.dot(frame.up),
        }
    }

    fn key_at(&self, keys: &Keys, station: f64) -> f64 {
        if self.line.is_closed() {
            keys.around(station, self.line.length())
        } else {
            keys.at(station)
        }
    }
}

#[cfg(test)]
mod tests;
