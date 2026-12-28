//! The road: a road of the engine, made from the survey of its centre line.
//!
//! The survey is a plan seen from above, with +X to the right and +Z up the page, and Y up:
//! a left-handed frame. The engine is right-handed, so the sign of one axis is turned once,
//! here ([`to_world`]). Everything of the survey goes through it. For this game it is X
//! that is turned: the models of its kits and the triangles of its ground are made in that
//! world, with the road leaving along +Z.

use glam::{DQuat, DVec3};
use vibe_engine::assets::road::{Band, CentreLine, Keys, Road, Section, SectionPoint};
use vibe_engine::prelude::*;

/// The survey of the road: a row every 0.5 m of its centre line, 2,400 m of it.
pub const STATIONS: &str = include_str!("../assets/copper-data-1/stations.csv");
/// For the first drive only: a straight of 400 m after 420 m, to stop on.
pub const RUNOFF: &str = include_str!("../assets/copper-data-1/proof-runoff.csv");
/// Where a car is put back on the road: a row every 0.5 m, in the right lane.
pub const RECOVERY: &str = include_str!("../assets/copper-data-1/recovery.csv");

/// The end of the first drive, in metres of the road. After it the straight begins.
pub const FIRST_DRIVE: f64 = 420.0;
/// How far apart the rows of the ground are, in metres: the spacing of the survey.
pub const GROUND_ROWS: f64 = 0.5;
/// How far the road falls from its middle to each edge, in metres: 2% of half a road of
/// 6.6 m to 7 m.
const CROWN: f64 = 0.068;

/// The kinds of surface of the road.
pub mod surface {
    /// The asphalt that is driven on.
    pub const ASPHALT: u8 = 0;
    /// The gravel beside the left edge, and the ditch.
    pub const GRAVEL: u8 = 1;
    /// The stone of the gutter and of the shoulder at the right edge.
    pub const STONE: u8 = 2;
    /// What rises and falls beside the road: the cut rock and the slope.
    pub const SLOPE: u8 = 3;
}

/// A point or a direction of the survey in the world of the engine.
#[must_use]
pub fn to_world(surveyed: DVec3) -> DVec3 {
    DVec3::new(-surveyed.x, surveyed.y, surveyed.z)
}

/// A point or a direction of the world of the engine in the survey.
#[must_use]
pub fn to_survey(point: DVec3) -> DVec3 {
    to_world(point)
}

/// One row of a table of the survey: the station, the centre, half the width of the
/// asphalt, and the slope of the bank.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Row {
    station: f64,
    centre: DVec3,
    half: f64,
    bank: f64,
}

/// Reads the rows of a table: the columns are found by their names in its first line.
fn rows(table: &str) -> Vec<Row> {
    let mut lines = table.lines();
    let names: Vec<&str> = lines.next().unwrap_or_default().split(',').collect();
    let column = |name: &str| names.iter().position(|column| *column == name);
    let columns = ["s", "x", "y", "z", "half", "bankSlope"].map(column);
    let row = |line: &str| {
        let numbers: Vec<f64> = line
            .split(',')
            .map(|n| n.trim().parse().ok())
            .collect::<Option<_>>()?;
        let at = |index: usize| numbers.get(columns[index]?).copied();
        Some(Row {
            station: at(0)?,
            centre: DVec3::new(at(1)?, at(2)?, at(3)?),
            half: at(4)?,
            bank: at(5)?,
        })
    };
    lines.filter_map(row).collect()
}

/// The road of the first drive: the survey as far as 420 m, and then the straight.
#[must_use]
pub fn first_drive() -> Road {
    let mut rows: Vec<Row> = rows(STATIONS);
    rows.retain(|row| row.station <= FIRST_DRIVE);
    rows.extend(self::rows(RUNOFF));
    let points: Vec<DVec3> = rows.iter().map(|row| to_world(row.centre)).collect();
    let line = CentreLine::through(&points, false).expect("the survey is a line");
    let key = |of: &dyn Fn(&Row) -> f64| {
        let keys = rows.iter().enumerate();
        let keys = keys.map(|(index, row)| (line.station_of_point(index), of(row)));
        Keys::new(keys.collect()).expect("the survey has numbers")
    };
    // The survey has the slope of the bank; a road of the engine has its angle, in degrees.
    let bank = key(&|row| row.bank.atan().to_degrees());
    let width = key(&|row| row.half * 2.0);
    Road { line, bank, width }
}

/// A cut across the road, as the second sheet of the road has it. The asphalt falls 2% from
/// its middle to each edge. To the left of it: gravel, a ditch, and the cut rock rising. To
/// the right: a stone gutter, a shoulder, and the slope falling away.
#[must_use]
pub fn section() -> Section {
    let (left, right, centre) = (
        SectionPoint::left,
        SectionPoint::right,
        SectionPoint::centre,
    );
    let band = |points: Vec<SectionPoint>, kind: u8| Band::new(points).of(kind, kind);
    let asphalt = vec![left(0.0, -CROWN), centre(0.0, 0.0), right(0.0, -CROWN)];
    let low = -CROWN;
    Section::default()
        .with(band(asphalt, surface::ASPHALT))
        .with(band(
            vec![
                left(0.9, low),
                left(0.625, low - 0.16),
                left(0.35, low),
                left(0.0, low),
            ],
            surface::GRAVEL,
        ))
        .with(band(
            vec![left(2.9, low + 5.0), left(0.9, low)],
            surface::SLOPE,
        ))
        .with(band(
            vec![
                right(0.0, low),
                right(0.42, low - 0.04),
                right(1.27, low - 0.04),
            ],
            surface::STONE,
        ))
        .with(band(
            vec![right(1.27, low - 0.04), right(9.27, low - 4.04)],
            surface::SLOPE,
        ))
}

/// A place to put the car back on the road: where it stands and how it is turned.
///
/// The rows of the survey are in the right lane, 8 cm over the road. The one that is taken
/// is the one for a station, kept between 2.5 m and the end of the first drive.
#[must_use]
pub fn recovery(station: f64) -> Transform {
    let station = station.clamp(2.5, FIRST_DRIVE);
    let mut lines = RECOVERY.lines().skip(1);
    let numbers = |line: &str| -> Option<Vec<f64>> {
        line.split(',').map(|n| n.trim().parse().ok()).collect()
    };
    let row = lines
        .find_map(|line| numbers(line).filter(|row| row.len() >= 10 && row[0] >= station))
        .unwrap_or_else(|| vec![0.0, 0.0, 0.08, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0]);
    let at = |index: usize| to_world(DVec3::new(row[index], row[index + 1], row[index + 2]));
    let (place, forward, up) = (at(1), at(4).normalize(), at(7).normalize());
    let right = forward.cross(up).normalize();
    let turn = DQuat::from_mat3(&glam::DMat3::from_cols(
        right,
        right.cross(forward),
        -forward,
    ));
    Transform::from_position(place.as_vec3()).with_rotation(turn.as_quat())
}

#[cfg(test)]
mod tests;
