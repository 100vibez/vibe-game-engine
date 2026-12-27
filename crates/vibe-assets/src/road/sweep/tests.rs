//! A section swept along a road (REQ-ASSET-038). The lanes are off here: these tests count
//! the corners of the bands themselves. `lanes.rs` has the tests with lanes.

mod lanes;
mod lay;

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use glam::{DVec3, Vec3};

use super::*;
use crate::road::{CentreLine, Keys, SectionPoint};

/// Rows at these spacings, and no lanes.
fn plain(drawn_spacing: f64, ground_spacing: f64) -> SweepOptions {
    SweepOptions::new(drawn_spacing, ground_spacing).without_lanes()
}

/// A level road of 100 m along -Z that is 8 m wide.
fn straight() -> Road {
    let ends = [DVec3::ZERO, DVec3::new(0.0, 0.0, -100.0)];
    Road::level(CentreLine::through(&ends, false).expect("a line"), 8.0)
}

/// A level closed road of 12 m width around a circle of 100 m.
fn ring() -> Road {
    let point = |index: usize| {
        let angle = TAU * index as f64 / 48.0;
        DVec3::new(100.0 * angle.cos(), 0.0, -100.0 * angle.sin())
    };
    let points: Vec<DVec3> = (0..48).map(point).collect();
    Road::level(CentreLine::through(&points, true).expect("a circle"), 12.0)
}

/// The deck, half a metre of grass at each side, and a wall of 0.5 m behind the grass that
/// faces the road.
fn with_walls() -> Section {
    let grass = |points| Band::new(points).of(2, 1);
    let wall = |points| Band::new(points).of(3, 2);
    Section::deck()
        .with(grass(vec![
            SectionPoint::left(0.5, 0.0),
            SectionPoint::left(0.0, 0.0),
        ]))
        .with(grass(vec![
            SectionPoint::right(0.0, 0.0),
            SectionPoint::right(0.5, 0.0),
        ]))
        .with(wall(vec![
            SectionPoint::left(0.5, 0.5),
            SectionPoint::left(0.5, 0.0),
        ]))
        .with(wall(vec![
            SectionPoint::right(0.5, 0.0),
            SectionPoint::right(0.5, 0.5),
        ]))
}

/// The normal of a triangle of the ground, by the order of its corners.
fn facing(mesh: &GroundMesh, triangle: [u32; 3]) -> Vec3 {
    let corner = |index: u32| Vec3::from(mesh.positions[index as usize]);
    let (a, b, c) = (
        corner(triangle[0]),
        corner(triangle[1]),
        corner(triangle[2]),
    );
    (b - a).cross(c - a).normalize()
}

#[test]
fn req_asset_038_a_deck_is_swept_into_rows_of_triangles_that_face_up() {
    let swept = straight().sweep_with(&Section::deck(), &plain(2.0, 0.5));

    let ground = &swept.ground[&0];
    // 201 rows of two corners, half a metre apart, and two triangles between each pair.
    assert_eq!((ground.positions.len(), ground.indices.len()), (402, 400));
    assert_eq!(ground.positions[0], [-4.0, 0.0, 0.0]);
    assert_eq!(ground.positions[1], [4.0, 0.0, 0.0]);
    assert_eq!(ground.positions[401], [4.0, 0.0, -100.0]);
    for triangle in &ground.indices {
        assert!((facing(ground, *triangle) - Vec3::Y).length() < 1.0e-6);
    }

    // What is drawn has its own rows: 51, two metres apart.
    let drawn = &swept.drawn[&0];
    assert_eq!((drawn.positions.len(), drawn.indices.len()), (102, 300));
    assert_eq!(drawn.normals[57], [0.0, 1.0, 0.0]);
    // A picture lies on it in metres: 8 m across, and 56 m along at row 28.
    assert_eq!(drawn.uvs[57], [8.0, 56.0]);
}

#[test]
fn req_asset_038_a_closed_road_joins_its_last_row_to_its_first() {
    let road = ring();
    let rows = (road.line.length() / 0.5).ceil() as usize;
    let swept = road.sweep_with(&Section::deck(), &plain(0.5, 0.5));

    let ground = &swept.ground[&0];
    assert_eq!(ground.positions.len(), rows * 2);
    assert_eq!(ground.indices.len(), rows * 2);
    // Every line across the road is a side of two triangles: nothing ends at the start.
    // Only the lines along the two edges have one.
    let mut sides: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for [a, b, c] in &ground.indices {
        for (from, to) in [(a, b), (b, c), (c, a)] {
            *sides.entry((*from.min(to), *from.max(to))).or_default() += 1;
        }
    }
    let open = sides.values().filter(|count| **count == 1).count();
    assert_eq!(open, rows * 2);
    assert!(sides.values().all(|count| *count <= 2));
    for triangle in &ground.indices {
        assert!(facing(ground, *triangle).y > 0.999_999);
    }

    // What is drawn has the first row again at the end, with the length of the road as its
    // place on a picture: a picture along the road does not run back over the last row.
    let drawn = &swept.drawn[&0];
    assert_eq!(drawn.positions.len(), (rows + 1) * 2);
    assert_eq!(drawn.indices.len(), rows * 6);
    assert_eq!(drawn.positions[rows * 2], drawn.positions[0]);
    assert_eq!(drawn.uvs[0][1], 0.0);
    assert_eq!(drawn.uvs[rows * 2][1], road.line.length() as f32);
}

#[test]
fn req_asset_038_the_rows_follow_the_bank_and_the_width() {
    let mut road = straight();
    road.bank = Keys::new(vec![(0.0, 0.0), (100.0, 30.0)]).expect("keys");
    road.width = Keys::new(vec![(0.0, 8.0), (100.0, 12.0)]).expect("keys");
    let swept = road.sweep_with(&Section::deck(), &plain(50.0, 50.0));

    // Half way: a bank of 15 degrees and a width of 10 m. At the end: 30 degrees, 12 m.
    let ground = &swept.ground[&0];
    let (left, right) = (
        Vec3::from(ground.positions[2]),
        Vec3::from(ground.positions[3]),
    );
    assert!((right.distance(left) - 10.0).abs() < 1.0e-5);
    let lift = 10.0 * 15.0_f32.to_radians().sin();
    assert!(
        (right.y - left.y - lift).abs() < 1.0e-5,
        "{left} and {right}"
    );
    let (left, right) = (
        Vec3::from(ground.positions[4]),
        Vec3::from(ground.positions[5]),
    );
    assert!((right - left - Vec3::new(12.0 * 0.866_025_4, 6.0, 0.0)).length() < 1.0e-5);
}

#[test]
fn req_asset_038_bands_go_to_the_mesh_of_their_material_and_of_their_kind() {
    let section = with_walls()
        .with(
            Band::new(vec![
                SectionPoint::centre(-1.0, 0.1),
                SectionPoint::centre(1.0, 0.1),
            ])
            .of(7, 7)
            .unseen(),
        )
        .with(
            Band::new(vec![
                SectionPoint::centre(-1.0, 0.2),
                SectionPoint::centre(1.0, 0.2),
            ])
            .of(8, 8)
            .untouched(),
        );
    let swept = straight().sweep_with(&section, &plain(50.0, 50.0));

    let drawn: Vec<u8> = swept.drawn.keys().copied().collect();
    let ground: Vec<u8> = swept.ground.keys().copied().collect();
    assert_eq!(drawn, [0, 1, 2, 8]);
    assert_eq!(ground, [0, 2, 3, 7]);
    // Both strips of grass are one mesh: three rows of two corners each.
    assert_eq!(swept.ground[&2].positions.len(), 12);
    assert_eq!(swept.ground[&2].indices.len(), 8);
    assert_eq!(swept.ground[&2].positions[0], [-4.5, 0.0, 0.0]);
}

#[test]
fn req_asset_038_a_wall_at_each_edge_faces_the_road() {
    let swept = straight().sweep_with(&with_walls(), &plain(50.0, 50.0));

    // The left wall first: it faces +X, to the road. The right one faces -X.
    let walls = &swept.ground[&3];
    for (index, triangle) in walls.indices.iter().enumerate() {
        let wanted = if index < 4 { Vec3::X } else { Vec3::NEG_X };
        assert!((facing(walls, *triangle) - wanted).length() < 1.0e-6);
    }
    let drawn = &swept.drawn[&2];
    assert_eq!(drawn.normals[0], [1.0, 0.0, 0.0]);
    assert_eq!(drawn.normals[6], [-1.0, 0.0, 0.0]);
    // Across a wall of half a metre, from its first point.
    assert_eq!((drawn.uvs[0], drawn.uvs[1]), ([0.0, 0.0], [0.5, 0.0]));
}

#[test]
fn req_asset_038_a_band_with_a_bend_has_a_normal_between_its_two_sides() {
    // A kerb: flat for a metre, then up at 45 degrees.
    let kerb = vec![
        SectionPoint::right(0.0, 0.0),
        SectionPoint::right(1.0, 0.0),
        SectionPoint::right(2.0, 1.0),
    ];
    let section = Section {
        bands: vec![Band::new(kerb)],
    };
    let swept = straight().sweep_with(&section, &plain(100.0, 100.0));

    let drawn = &swept.drawn[&0];
    assert_eq!(drawn.normals[0], [0.0, 1.0, 0.0]);
    let bend = Vec3::from(drawn.normals[1]);
    let wanted = Vec3::new(
        -22.5_f32.to_radians().sin(),
        22.5_f32.to_radians().cos(),
        0.0,
    );
    assert!((bend - wanted).length() < 1.0e-6, "{bend}");
    let slope = Vec3::from(drawn.normals[2]);
    assert!((slope - Vec3::new(-1.0, 1.0, 0.0).normalize()).length() < 1.0e-6);
    // One metre flat and 1.41 m up the slope.
    assert!((drawn.uvs[2][0] - 2.414_213_5).abs() < 1.0e-6);
}
