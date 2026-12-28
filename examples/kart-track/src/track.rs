//! The track: a road of the engine, made from the table of its centre line.

use vibe_engine::assets::road::{Band, Gates, Road, Section, SectionPoint};

use crate::survey;

/// The kinds of surface of the track.
pub mod surface {
    /// The deck that is raced on.
    pub const DECK: u8 = 0;
    /// The strip beside the deck.
    pub const RUNOFF: u8 = 2;
    /// The rail at the edge.
    pub const RAIL: u8 = 3;
}

/// Where a rail has a bay with its middle at a station, so that no post stands beside what
/// is there: the station and the side of the road, -1 for the left and 1 for the right.
/// At 444 m the trailing foot of the press of the Print Works stands beside the right rail.
pub const FREE_BAYS: [(f64, f64); 1] = [(444.0, 1.0)];

/// How far apart the rows of the ground are, in metres: the spacing of the table.
pub const GROUND_ROWS: f64 = 0.5;
/// How wide the strip beside the deck is, in metres.
const RUNOFF: f64 = 0.6;
/// The stations of the gates of a lap. The last one is the line across the start.
const GATES: [f64; 8] = [160.0, 340.0, 520.0, 700.0, 900.0, 1100.0, 1330.0, 1440.0];

/// The two bends that the drift is judged in: from where the driver begins to drift to
/// where the drift is let go, in stations.
pub const DRIFT_BENDS: [(f64, f64); 2] = [(195.0, 240.0), (340.0, 390.0)];
/// The stretches that are timed around these bends, in stations.
pub const TIMED: [(f64, f64); 2] = [(195.0, 265.0), (340.0, 430.0)];

/// The road of the main lap.
#[must_use]
pub fn road() -> Road {
    survey::road(survey::MAIN, true)
}

/// The deck from edge to edge. The sweep of the engine cuts it into lanes of a metre or
/// less, so that a wheel does not feel a change of slope twice in every row of a bend.
fn deck() -> Band {
    Band::new(vec![
        SectionPoint::left(0.0, 0.0),
        SectionPoint::right(0.0, 0.0),
    ])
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
