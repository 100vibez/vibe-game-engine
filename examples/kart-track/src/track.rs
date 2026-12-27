//! The track: a road of the engine, made from the table of its centre line.

use glam::DVec3;
use vibe_engine::assets::road::{Band, CentreLine, Gates, Keys, Road, Section, SectionPoint};

/// The table of the main lap: a sample every half metre, with the bank in degrees and the
/// width in metres. Its map has +X to the right and +Z up the page.
const TABLE: &str = include_str!("../assets/main.csv");

/// The kinds of surface of the track.
pub mod surface {
    /// The deck that is raced on.
    pub const DECK: u8 = 0;
    /// The strip beside the deck.
    pub const RUNOFF: u8 = 2;
    /// The rail at the edge.
    pub const RAIL: u8 = 3;
}

/// How far apart the rows of the ground are, in metres: the spacing of the table.
pub const GROUND_ROWS: f64 = 0.5;
/// How wide the strip beside the deck is, in metres.
const RUNOFF: f64 = 0.6;
/// How many lanes of a metre the deck has on each side of its middle. The road is nowhere
/// narrower than 11 m, so the last lane is half a metre wide or more.
const LANES: i32 = 5;
/// The stations of the gates of a lap. The last one is the line across the start.
const GATES: [f64; 8] = [160.0, 340.0, 520.0, 700.0, 900.0, 1100.0, 1330.0, 1440.0];

/// The two bends that the drift is judged in: from where the driver begins to drift to
/// where the drift is let go, in stations.
pub const DRIFT_BENDS: [(f64, f64); 2] = [(195.0, 240.0), (340.0, 390.0)];
/// The stretches that are timed around these bends, in stations.
pub const TIMED: [(f64, f64); 2] = [(195.0, 265.0), (340.0, 430.0)];

/// The road of the main lap.
///
/// # Panics
///
/// When the table that is built into the program is not a table of a road.
#[must_use]
pub fn road() -> Road {
    let rows: Vec<[f64; 6]> = TABLE.lines().skip(1).filter_map(row).collect();
    // The engine has -Z forward where +X is to the right: the sign of Z is turned, or the
    // track would be its own mirror picture and its bends would go the other way.
    let point = |row: &[f64; 6]| DVec3::new(row[1], row[2], -row[3]);
    let points: Vec<DVec3> = rows.iter().map(point).collect();
    let line = CentreLine::through(&points, true).expect("the table is a closed line");
    let key = |column: usize| {
        let keys = rows.iter().enumerate().take(rows.len() - 1);
        let keys = keys.map(|(index, row)| (line.station_of_point(index), row[column]));
        Keys::new(keys.collect()).expect("the table has numbers")
    };
    let (bank, width) = (key(4), key(5));
    Road { line, bank, width }
}

/// One row of the table: station, x, y, z, bank, width.
fn row(line: &str) -> Option<[f64; 6]> {
    let mut numbers = line.split(',').map(|number| number.trim().parse::<f64>());
    let mut row = [0.0; 6];
    for number in &mut row {
        *number = numbers.next()?.ok()?;
    }
    Some(row)
}

/// The deck from edge to edge, in lanes of a metre.
///
/// In a bend the inner edge of a road is shorter than the outer one, so it climbs and
/// falls more steeply. A deck of one piece across would be two triangles between two rows,
/// one with the slope of each edge, and a wheel would feel a change of slope twice in every
/// row: at 22 m/s its damper pushed with 200 N more and less, 44 times a second. Between
/// the edges of a lane of a metre the slopes differ fourteen times less.
fn deck() -> Band {
    let mut points = vec![SectionPoint::left(0.0, 0.0)];
    points.extend((-LANES..=LANES).map(|lane| SectionPoint::centre(f64::from(lane), 0.0)));
    points.push(SectionPoint::right(0.0, 0.0));
    Band::new(points)
}

/// A cut across the track: the flat deck, a strip beside it at each edge, and a rail of
/// 0.55 m that leans away from the deck and is round at its top. The deck is 0.4 m thick;
/// its sides are drawn and nothing meets them.
#[must_use]
pub fn section() -> Section {
    let runoff = |points| Band::new(points).of(surface::RUNOFF, 1);
    let rail = |points| Band::new(points).of(surface::RAIL, 2);
    let side = |points| Band::new(points).of(surface::RAIL, 2).untouched();
    let foot = RUNOFF;
    Section::default()
        .with(deck())
        .with(runoff(vec![
            SectionPoint::left(foot, 0.0),
            SectionPoint::left(0.0, 0.0),
        ]))
        .with(runoff(vec![
            SectionPoint::right(0.0, 0.0),
            SectionPoint::right(foot, 0.0),
        ]))
        .with(rail(vec![
            SectionPoint::left(foot + 0.25, 0.55),
            SectionPoint::left(foot + 0.1, 0.45),
            SectionPoint::left(foot + 0.02, 0.25),
            SectionPoint::left(foot, 0.0),
        ]))
        .with(rail(vec![
            SectionPoint::right(foot, 0.0),
            SectionPoint::right(foot + 0.02, 0.25),
            SectionPoint::right(foot + 0.1, 0.45),
            SectionPoint::right(foot + 0.25, 0.55),
        ]))
        .with(side(vec![
            SectionPoint::left(foot + 0.25, -0.4),
            SectionPoint::left(foot + 0.25, 0.55),
        ]))
        .with(side(vec![
            SectionPoint::right(foot + 0.25, 0.55),
            SectionPoint::right(foot + 0.25, -0.4),
        ]))
}

/// The gates of a lap.
#[must_use]
pub fn gates(road: &Road) -> Gates {
    Gates::new(GATES.to_vec(), Some(road.line.length()))
}

/// A gate that is only the line across the start: passing it starts the clock.
#[must_use]
pub fn start_line(road: &Road) -> Gates {
    Gates::new(vec![0.0], Some(road.line.length()))
}
