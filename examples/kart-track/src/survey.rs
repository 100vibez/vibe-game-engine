//! The survey of the designer, and the one place where it becomes the space of the engine.
//!
//! The survey is a plan seen from above, with +X to the right and +Z up the page, and Y up.
//! That is a left-handed frame, and the engine is right-handed: with -Z forward, +X is to
//! the right. So the sign of Z is turned, once and here. Without it the track would be its
//! own mirror picture, every left bend a right one; with it a second time, the same.
//!
//! A kit of the game has its own frame, a right-handed one: its nose along +Z and +X at the
//! driver's left. It is placed by half a turn about the up axis, and nothing is mirrored.
//! A sheet that gives a place as metres across to the driver's right and metres along the
//! road means the point (-across, 0, along) of the kit.

use glam::{DQuat, DVec3};
use vibe_engine::assets::road::{CentreLine, Keys, Road, RoadFrame};
use vibe_engine::prelude::Transform;

/// The table of the main lap: a sample every half metre, with the bank in degrees and the
/// width in metres.
pub const MAIN: &str = include_str!("../assets/main.csv");

/// The table of the cut over the cloth, which leaves the main lap at 744 m.
pub const CLOTH: &str = include_str!("../assets/cloth.csv");

/// The table of the cut over the plank, which leaves the main lap at 1,200 m.
pub const PLANK: &str = include_str!("../assets/plank.csv");

/// A point of the survey as a point of the engine.
#[must_use]
pub fn to_engine(surveyed: DVec3) -> DVec3 {
    DVec3::new(surveyed.x, surveyed.y, -surveyed.z)
}

/// A point of the engine as a point of the survey: the same turn, back.
#[must_use]
pub fn to_survey(point: DVec3) -> DVec3 {
    DVec3::new(point.x, point.y, -point.z)
}

/// A route of the survey as a road of the engine: a lap that closes, or a cut that does not.
///
/// # Panics
///
/// When the table is not a table of a road. The tables are built into the program.
#[must_use]
pub fn road(table: &str, is_closed: bool) -> Road {
    let rows: Vec<[f64; 6]> = table.lines().skip(1).filter_map(row).collect();
    let point = |row: &[f64; 6]| to_engine(DVec3::new(row[1], row[2], row[3]));
    let points: Vec<DVec3> = rows.iter().map(point).collect();
    let line = CentreLine::through(&points, is_closed).expect("the table is a line");
    // The last row of a lap is its first one again.
    let keyed = rows.len() - usize::from(is_closed);
    let key = |column: usize| {
        let keys = rows.iter().enumerate().take(keyed);
        let keys = keys.map(|(index, row)| (line.station_of_point(index), row[column]));
        Keys::new(keys.collect()).expect("the table has numbers")
    };
    let (bank, width) = (key(4), key(5));
    Road { line, bank, width }
}

/// One row of a table: station, x, y, z, bank, width.
fn row(line: &str) -> Option<[f64; 6]> {
    let mut numbers = line.split(',').map(|number| number.trim().parse::<f64>());
    let mut row = [0.0; 6];
    for number in &mut row {
        *number = numbers.next()?.ok()?;
    }
    Some(row)
}

/// Where a kit of the game stands: at a station of a route, upright, its nose along the
/// road.
#[derive(Debug, Clone, Copy)]
pub struct Site(pub RoadFrame);

impl Site {
    /// The site at a station of a road.
    #[must_use]
    pub fn at(road: &Road, station: f64) -> Self {
        Self(road.frame(station).upright())
    }

    /// The transform of the root of a kit that stands here: the turn of the road, and half
    /// a turn about the up axis, because a kit has its nose along +Z and the engine along
    /// -Z.
    #[must_use]
    pub fn transform(&self) -> Transform {
        let turn = self.0.turn() * DQuat::from_rotation_y(std::f64::consts::PI);
        Transform::from_position(self.0.centre.as_vec3()).with_rotation(turn.as_quat())
    }

    /// A point of a kit that stands here, in the space of the engine. The same point as the
    /// transform gives, without its rounding.
    #[must_use]
    pub fn point(&self, of_the_kit: DVec3) -> DVec3 {
        let RoadFrame {
            centre,
            forward,
            right,
            up,
        } = self.0;
        centre - of_the_kit.x * right + of_the_kit.y * up + of_the_kit.z * forward
    }
}

#[cfg(test)]
mod tests;
