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
/// The inner faces of the walls beside the road: a row every 0.5 m.
pub const WALLS: &str = include_str!("../assets/copper-data-1/walls.csv");

/// The end of the first drive, a station of the survey. After it the straight begins.
pub const FIRST_DRIVE: f64 = 420.0;
/// Where the car stands at the start, a station of the survey.
pub const START: f64 = 2.5;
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

/// A road of the engine through rows of the survey, and the station of the road at each.
fn through(rows: &[Row]) -> (Road, Vec<f64>) {
    let points: Vec<DVec3> = rows.iter().map(|row| to_world(row.centre)).collect();
    let line = CentreLine::through(&points, false).expect("the survey is a line");
    let stations: Vec<f64> = (0..rows.len())
        .map(|row| line.station_of_point(row))
        .collect();
    let key = |of: &dyn Fn(&Row) -> f64| {
        let keys = stations
            .iter()
            .zip(rows)
            .map(|(station, row)| (*station, of(row)));
        Keys::new(keys.collect()).expect("the survey has numbers")
    };
    // The survey has the slope of the bank; a road of the engine has its angle, in degrees.
    let bank = key(&|row| row.bank.atan().to_degrees());
    let width = key(&|row| row.half * 2.0);
    (Road { line, bank, width }, stations)
}

/// A point of the middle of a road that is in the world of the engine already.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// Its station, as its route counts it.
    pub station: f64,
    /// Where it is.
    pub centre: DVec3,
    /// The width of the asphalt there, in metres.
    pub width: f64,
    /// How much the road rises to the right there, in metres for each metre.
    pub rise: f64,
}

/// The road of the first drive, with the stations of its survey.
///
/// A station of the survey is a length along the points of its table. The line of the
/// engine through those points is a curve, and a little longer: 0.8 m on these 820 m. What
/// a sheet of the design says of a station is found through [`Course::at`].
#[derive(Debug, Clone)]
pub struct Course {
    /// The whole road: the survey as far as 420 m, and then the straight.
    pub road: Road,
    /// The stations of the road at the stations of the survey, and the other way.
    to_road: Keys,
    to_survey: Keys,
}
resource!(Course);

impl Course {
    /// The road of the first drive.
    #[must_use]
    pub fn first_drive() -> Self {
        let mut rows: Vec<Row> = rows(STATIONS);
        rows.retain(|row| row.station <= FIRST_DRIVE);
        rows.extend(self::rows(RUNOFF));
        let (road, stations) = through(&rows);
        let pairs = || stations.iter().zip(&rows);
        let to_road = pairs().map(|(station, row)| (row.station, *station));
        let to_survey = pairs().map(|(station, row)| (*station, row.station));
        Self {
            road,
            to_road: Keys::new(to_road.collect()).expect("the survey has rows"),
            to_survey: Keys::new(to_survey.collect()).expect("the survey has rows"),
        }
    }

    /// The road through points that are in the world of the engine already, as the route
    /// of a pack gives them: nothing of them goes through [`to_world`]. Their stations are
    /// those of [`Self::at`] and [`Self::surveyed`]. `None` when the points are not a line.
    #[must_use]
    pub fn through_points(points: &[Point]) -> Option<Self> {
        let centres: Vec<DVec3> = points.iter().map(|point| point.centre).collect();
        let line = CentreLine::through(&centres, false).ok()?;
        let stations: Vec<f64> = (0..points.len())
            .map(|point| line.station_of_point(point))
            .collect();
        let pairs = || stations.iter().zip(points);
        let key = |of: &dyn Fn(&Point) -> f64| {
            Keys::new(pairs().map(|(at, point)| (*at, of(point))).collect())
        };
        // A road of the engine has the angle of its bank, in degrees: positive lifts the
        // right edge, as a rise to the right does.
        let bank = key(&|point| point.rise.atan().to_degrees())?;
        let width = key(&|point| point.width)?;
        let to_road = pairs().map(|(at, point)| (point.station, *at));
        let to_survey = pairs().map(|(at, point)| (*at, point.station));
        Some(Self {
            road: Road { line, bank, width },
            to_road: Keys::new(to_road.collect())?,
            to_survey: Keys::new(to_survey.collect())?,
        })
    }

    /// The station of the road at a station of the survey.
    #[must_use]
    pub fn at(&self, surveyed: f64) -> f64 {
        self.to_road.at(surveyed)
    }

    /// The station of the survey at a station of the road.
    #[must_use]
    pub fn surveyed(&self, station: f64) -> f64 {
        self.to_survey.at(station)
    }
}

/// The two parts of the road, each a road of its own: the first drive as far as 420 m, and
/// the straight after it. The ground beside the asphalt is swept from both. The asphalt of
/// the first has its own triangles ([`crate::ground`]).
#[must_use]
pub fn parts() -> [Road; 2] {
    let mut first: Vec<Row> = rows(STATIONS);
    first.retain(|row| row.station <= FIRST_DRIVE);
    let mut after = vec![first[first.len() - 1]];
    after.extend(rows(RUNOFF));
    [through(&first).0, through(&after).0]
}

/// A cut across the road, as the second sheet of the road has it. The asphalt falls 2% from
/// its middle to each edge. To the left of it: gravel, a ditch, and the cut rock rising. To
/// the right: a stone gutter, a shoulder, and the slope falling away.
///
/// What is beside the asphalt begins a hand under its edge, so that no wheel finds a gap
/// where the asphalt has its own triangles ([`crate::ground`]).
#[must_use]
pub fn section() -> Section {
    let (left, right, centre) = (
        SectionPoint::left,
        SectionPoint::right,
        SectionPoint::centre,
    );
    let band = |points: Vec<SectionPoint>, kind: u8| Band::new(points).of(kind, kind);
    let low = -CROWN;
    let asphalt = vec![left(0.0, low), centre(0.0, 0.0), right(0.0, low)];
    Section::default()
        .with(band(asphalt, surface::ASPHALT))
        .with(band(
            vec![
                left(0.9, low),
                left(0.625, low - 0.16),
                left(0.35, low),
                left(0.0, low - 0.004),
                left(-0.1, low - 0.04),
            ],
            surface::GRAVEL,
        ))
        .with(band(
            vec![left(2.9, low + 5.0), left(0.9, low)],
            surface::SLOPE,
        ))
        .with(band(
            vec![
                right(-0.1, low - 0.04),
                right(0.0, low - 0.004),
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

/// What the plain road is drawn with, beyond the kinds of surface: the paint of the edge
/// lines and the grass of the verges of the straight.
pub mod plain {
    /// The white paint of an edge line.
    pub const PAINT: u8 = 4;
    /// The grass of a verge.
    pub const GRASS: u8 = 5;
}

/// A cut across the straight after 420 m: the asphalt with a white line at each edge, and
/// a verge of grass that falls away gently at each side, so that the valley and the sky
/// are ahead and no end of the ground is seen from the road.
#[must_use]
pub fn runoff_section() -> Section {
    let (left, right, centre) = (
        SectionPoint::left,
        SectionPoint::right,
        SectionPoint::centre,
    );
    let low = -CROWN;
    let asphalt = vec![left(0.0, low), centre(0.0, 0.0), right(0.0, low)];
    // A line lies 12 cm wide, 13 cm inside the edge, a finger over the asphalt.
    let line = |edge: fn(f64, f64) -> SectionPoint| {
        let points = vec![edge(-0.25, low + 0.012), edge(-0.13, low + 0.009)];
        Band::new(points)
            .of(surface::ASPHALT, plain::PAINT)
            .untouched()
    };
    let verge = |edge: fn(f64, f64) -> SectionPoint| {
        let points = vec![
            edge(-0.1, low - 0.04),
            edge(0.0, low - 0.004),
            edge(6.0, low - 0.25),
            edge(40.0, low - 6.0),
        ];
        Band::new(points).of(surface::GRAVEL, plain::GRASS)
    };
    // A band is given from the left to the right.
    let mirrored = |band: Band| {
        let mut points = band.points.clone();
        points.reverse();
        Band { points, ..band }
    };
    Section::default()
        .with(
            Band::new(asphalt)
                .of(surface::ASPHALT, surface::ASPHALT)
                .textured(0.0, 1.0),
        )
        .with(mirrored(line(left)))
        .with(line(right))
        .with(mirrored(verge(left)))
        .with(verge(right))
}

/// The walls beside the first drive, as boxes without ends to run into: for each stretch
/// of wall the triangles of its inner face, its top and its back, 0.4 m behind.
///
/// The survey has the inner face: a row every 0.5 m with its seat and its top. `outward`
/// says which way is away from the road at a point of the world, level.
#[must_use]
pub fn walls(outward: &dyn Fn(DVec3) -> DVec3) -> (Vec<[f32; 3]>, Vec<u32>) {
    let (mut positions, mut indices) = (Vec::new(), Vec::new());
    let mut before: Option<(String, f64)> = None;
    for line in WALLS.lines().skip(1) {
        let cells: Vec<&str> = line.split(',').collect();
        let numbers: Vec<f64> = cells
            .iter()
            .skip(2)
            .filter_map(|n| n.trim().parse().ok())
            .collect();
        let [station, x, seat, z, top] = numbers[..] else {
            continue;
        };
        if station > FIRST_DRIVE {
            continue;
        }
        let stretch = format!("{},{}", cells[0], cells[1]);
        let foot = to_world(DVec3::new(x, seat, z));
        let back = foot + outward(foot) * 0.4;
        let rise = DVec3::Y * (top - seat);
        // A row: the foot of the face, lowered into the ground, its top, and the same behind.
        let row = [
            foot - DVec3::Y * 0.5,
            foot + rise,
            back + rise,
            back - DVec3::Y * 0.5,
        ];
        let first = u32::try_from(positions.len()).expect("a wall of fewer points");
        positions.extend(row.map(|point| point.as_vec3().to_array()));
        let follows = before
            .as_ref()
            .is_some_and(|(name, last)| *name == stretch && (station - last).abs() < 0.75);
        if follows {
            for side in 0..3 {
                let (a, b) = (first - 4 + side, first + side);
                indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        before = Some((stretch, station));
    }
    (positions, indices)
}

/// A place to put the car back on the road: where it stands and how it is turned.
///
/// The rows of the survey are in the right lane, 8 cm over the road. The one that is taken
/// is the one for a station of the survey, kept between 2.5 m and the end of the first
/// drive.
#[must_use]
pub fn recovery(station: f64) -> Transform {
    let station = station.clamp(START, FIRST_DRIVE);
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
