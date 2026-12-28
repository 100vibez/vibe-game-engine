//! What the car stands on and runs into: the ground of the road, the asphalt of its maker
//! on the first 420 m, and the walls. And the plain picture of the road, for where its
//! models are not there.

use std::collections::BTreeMap;

use glam::DVec3;
use vibe_engine::assets::road::{DrawnMesh, SweepOptions, SweptRoad};

use crate::ground;
use crate::road::{self, surface, Course};

/// How far apart the rows of the picture of the plain road are, in metres.
const DRAWN_ROWS: f64 = 1.0;

/// Triangles of one kind of surface.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Piece {
    /// The kind of surface ([`surface`]).
    pub kind: u8,
    /// Its points.
    pub positions: Vec<[f32; 3]>,
    /// Its triangles: three points each.
    pub indices: Vec<u32>,
}

/// What is made for a course.
#[derive(Debug, Clone, Default)]
pub struct Made {
    /// What the wheels and the shell of the car meet.
    pub ground: Vec<Piece>,
    /// The plain picture of the first 420 m, by kind of surface.
    pub first: BTreeMap<u8, DrawnMesh>,
    /// The plain picture of the straight after them.
    pub after: BTreeMap<u8, DrawnMesh>,
    /// Whether the asphalt of the first 420 m is that of its maker. If not, it is swept
    /// from the survey.
    pub has_contacts: bool,
}

/// Takes the ground of a swept road as pieces.
fn pieces(swept: &mut SweptRoad, without: Option<u8>) -> Vec<Piece> {
    let ground = std::mem::take(&mut swept.ground).into_iter();
    let ground = ground.filter(|(kind, _)| Some(*kind) != without);
    let piece = |(kind, mesh): (u8, vibe_engine::assets::road::GroundMesh)| Piece {
        kind,
        positions: mesh.positions,
        indices: mesh.indices.into_iter().flatten().collect(),
    };
    ground.map(piece).collect()
}

/// Makes the ground and the plain picture of a course.
#[must_use]
pub fn made(course: &Course) -> Made {
    let options = SweepOptions::new(DRAWN_ROWS, road::GROUND_ROWS);
    let [first, after] = road::parts();
    let mut first = first.sweep_with(&road::section(), &options);
    let mut after = after.sweep_with(&road::runoff_section(), &options);
    let contacts = ground::read(&ground::folder());
    if let Err(error) = &contacts {
        log::warn!("the asphalt is swept from the survey, without the bed of the gutter: {error}");
    }
    // Where the asphalt has its own triangles, the swept one is not under the wheels.
    let swept = contacts.is_ok().then_some(surface::ASPHALT);
    let mut ground = pieces(&mut first, swept);
    ground.extend(pieces(&mut after, None));
    let has_contacts = contacts.is_ok();
    if let Ok(contacts) = contacts {
        ground.push(Piece {
            kind: surface::ASPHALT,
            positions: contacts.positions,
            indices: contacts.indices,
        });
    }
    // Away from the road at a point: to the side of the road on which the point is.
    let outward = |point: DVec3| {
        let place = course.road.place_of(point, None);
        let right = course.road.frame(place.station).right;
        DVec3::new(right.x, 0.0, right.z).normalize_or_zero() * place.right.signum()
    };
    let (positions, indices) = road::walls(&outward);
    ground.push(Piece {
        kind: surface::SLOPE,
        positions,
        indices,
    });
    Made {
        ground,
        first: first.drawn,
        after: after.drawn,
        has_contacts,
    }
}
