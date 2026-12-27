//! A mesh laid on a band of a road (REQ-ASSET-041).

use glam::{DVec3, Vec2, Vec3};

use super::{ring, straight};
use crate::road::{Band, CentreLine, DrawnMesh, Keys, Road, Section, SectionPoint, SweepOptions};

/// The deck from edge to edge.
fn deck() -> Band {
    Band::new(vec![
        SectionPoint::left(0.0, 0.0),
        SectionPoint::right(0.0, 0.0),
    ])
}

/// A flat plate that faces up: from `left` to `right` of the centre line, `long` metres
/// along the road from where it is laid, `over` metres over the road.
fn plate(left: f32, right: f32, long: f32, over: f32) -> DrawnMesh {
    DrawnMesh {
        positions: vec![
            [left, over, 0.0],
            [right, over, 0.0],
            [right, over, -long],
            [left, over, -long],
        ],
        normals: vec![[0.0, 1.0, 0.0]; 4],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

/// A road of 60 m and 8 m width over a crest with a radius of 100 m.
fn crest() -> Road {
    let point = |index: i32| {
        let angle = f64::from(index) * 0.01;
        DVec3::new(0.0, 100.0 * angle.cos() - 100.0, -100.0 * angle.sin())
    };
    let points: Vec<DVec3> = (-30..=30).map(point).collect();
    Road::level(CentreLine::through(&points, false).expect("a line"), 8.0)
}

/// The triangles of a mesh, as their corners.
fn triangles(positions: &[[f32; 3]], indices: &[u32]) -> Vec<[Vec3; 3]> {
    let corner = |index: &u32| Vec3::from(positions[*index as usize]);
    let triangle = |three: &[u32; 3]| three.map(|index| corner(&index));
    indices.as_chunks::<3>().0.iter().map(triangle).collect()
}

/// How far a point is over a surface of triangles: along the normal of the triangle that it
/// is over, and of those the nearest. Negative under it.
fn over(surface: &[[Vec3; 3]], point: Vec3) -> f32 {
    let mut nearest = f32::MAX;
    for [a, b, c] in surface {
        let normal = (*b - *a).cross(*c - *a);
        let area = normal.length();
        let normal = normal / area;
        let height = (point - *a).dot(normal);
        let foot = point - normal * height;
        let part = |from: Vec3, to: Vec3| (to - from).cross(foot - from).dot(normal) / area;
        let inside = [part(*a, *b), part(*b, *c), part(*c, *a)];
        if inside.iter().all(|part| *part > -1.0e-4) && height.abs() < nearest.abs() {
            nearest = height;
        }
    }
    nearest
}

/// The least and the most that the corners and the middles of the triangles of a laid mesh
/// are over a surface.
fn clearance(laid: &DrawnMesh, surface: &[[Vec3; 3]]) -> (f32, f32) {
    let mut points: Vec<Vec3> = laid.positions.iter().map(|at| Vec3::from(*at)).collect();
    let middle = |[a, b, c]: [Vec3; 3]| (a + b + c) / 3.0;
    points.extend(
        triangles(&laid.positions, &laid.indices)
            .into_iter()
            .map(middle),
    );
    let heights = points.into_iter().map(|point| over(surface, point));
    heights.fold((f32::MAX, f32::MIN), |(least, most), height| {
        (least.min(height), most.max(height))
    })
}

/// The area of a mesh, in square metres.
fn area(mesh: &DrawnMesh) -> f32 {
    let area = |[a, b, c]: [Vec3; 3]| (b - a).cross(c - a).length() / 2.0;
    triangles(&mesh.positions, &mesh.indices)
        .into_iter()
        .map(area)
        .sum()
}

// REQ-ASSET-041, criterion 6
#[test]
fn req_asset_041_a_mesh_on_a_straight_level_road_is_moved_and_nothing_else() {
    let options = SweepOptions::new(2.0, 0.5);
    let mark = plate(-0.25, 0.75, 3.0, 0.004);
    let laid = straight().lay(&mark, 10.0, &deck(), &options);

    // It is cut at the row at 12 m, at the lane at the middle line, and across each quad:
    // more than its two triangles, with the same area.
    assert!(laid.indices.len() > 6 * 3, "{}", laid.indices.len());
    assert!((area(&laid) - 3.0).abs() < 1.0e-4);
    for (index, at) in laid.positions.iter().enumerate() {
        // Every corner is where the plate has it, 10 m along the road.
        assert!((-0.25..=0.75).contains(&at[0]) && (-13.0..=-10.0).contains(&at[2]));
        assert!((at[1] - 0.004).abs() < 1.0e-7);
        assert_eq!(laid.normals[index], [0.0, 1.0, 0.0]);
        // Its place on the picture is carried: across by x, along by z.
        let wanted = Vec2::new(at[0] + 0.25, (-10.0 - at[2]) / 3.0);
        assert!((Vec2::from(laid.uvs[index]) - wanted).length() < 1.0e-5);
    }
    // Every triangle still faces up.
    for [a, b, c] in triangles(&laid.positions, &laid.indices) {
        assert!((b - a).cross(c - a).y > 0.0);
    }
}

// REQ-ASSET-041, criterion 7
#[test]
fn req_asset_041_a_mark_stays_over_the_road_on_a_crest() {
    let road = crest();
    let options = SweepOptions::new(2.0, 0.5);
    let swept = road.sweep_with(&Section::deck(), &options);
    let drawn = &swept.drawn[&0];
    let surface = triangles(&drawn.positions, &drawn.indices);

    // A mark of 1 m by 4 m, 4 mm over the road, from 28 m to 32 m: over the top.
    let mark = plate(-0.5, 0.5, 4.0, 0.004);
    let laid = road.lay(&mark, 28.0, &deck(), &options);
    let (least, most) = clearance(&laid, &surface);
    assert!(least > 0.003_95 && most < 0.004_05, "{least} to {most}");

    // Its corners alone, each at its own place and joined as they were: the middle of the
    // mark is more than a centimetre under what is drawn of the road.
    let place = |at: &[f32; 3]| {
        let frame = road.frame(28.0 - f64::from(at[2]));
        (frame.centre + frame.right * f64::from(at[0]) + frame.up * f64::from(at[1])).as_vec3()
    };
    let corners: Vec<Vec3> = mark.positions.iter().map(place).collect();
    let middle = (corners[0] + corners[1] + corners[2] + corners[3]) / 4.0;
    assert!(over(&surface, middle) < -0.01, "{}", over(&surface, middle));
}

// REQ-ASSET-041, criterion 8
#[test]
fn req_asset_041_a_mark_lies_on_the_facets_of_a_road_whose_lean_changes() {
    let mut road = straight();
    road.width = Keys::new(vec![(0.0, 12.0), (100.0, 14.0)]).expect("keys");
    road.bank = Keys::new(vec![(0.0, 0.0), (100.0, 20.0)]).expect("keys");
    let options = SweepOptions::new(2.0, 0.5);
    let swept = road.sweep_with(&Section::deck(), &options);

    // A mark across three lanes and three rows of what is drawn.
    let mark = plate(-1.6, 1.7, 5.0, 0.004);
    let drawn = &swept.drawn[&0];
    let laid = road.lay(&mark, 40.5, &deck(), &options);
    let surface = triangles(&drawn.positions, &drawn.indices);
    let (least, most) = clearance(&laid, &surface);
    assert!(least > 0.003_95 && most < 0.004_05, "{least} to {most}");

    // Laid on the ground, it lies on the rows that wheels meet.
    let ground = &swept.ground[&0];
    let flat: Vec<u32> = ground.indices.iter().flatten().copied().collect();
    let surface = triangles(&ground.positions, &flat);
    let on_ground = road.lay_on_ground(&mark, 40.5, &deck(), &options);
    let (least, most) = clearance(&on_ground, &surface);
    assert!(least > 0.003_95 && most < 0.004_05, "{least} to {most}");
    assert!(on_ground.indices.len() > laid.indices.len());

    // The normals lean with the road: 8.5 degrees at 42.5 m.
    let lean = laid
        .normals
        .iter()
        .map(|normal| normal[0])
        .fold(0.0, f32::min);
    assert!(lean < -0.14 && lean > -0.16, "{lean}");
}

// REQ-ASSET-041, criterion 9
#[test]
fn req_asset_041_a_mark_across_the_start_of_a_closed_road_is_one_mesh() {
    let road = ring();
    let options = SweepOptions::new(2.0, 0.5);
    // Half a metre before the line to half a metre after it.
    let mark = plate(-3.0, 3.0, 1.0, 0.004);
    let laid = road.lay(&mark, -0.5, &deck(), &options);

    let start = Vec3::new(100.0, 0.004, 0.0);
    for at in &laid.positions {
        assert!((Vec3::from(*at) - start).length() < 3.1, "{at:?}");
    }
    assert!((area(&laid) - 6.0).abs() < 0.01, "{}", area(&laid));
    // Asked for by a station one lap further on, it is the same mesh.
    let again = road.lay(&mark, road.line.length() - 0.5, &deck(), &options);
    assert_eq!(again.indices, laid.indices);
    for (one, other) in laid.positions.iter().zip(&again.positions) {
        assert!((Vec3::from(*one) - Vec3::from(*other)).length() < 1.0e-4);
    }
}

// REQ-ASSET-041, criterion 11
#[test]
fn req_asset_041_a_mesh_laid_from_an_edge_follows_it_where_the_road_gets_wider() {
    let mut road = straight();
    road.width = Keys::new(vec![(0.0, 8.0), (100.0, 12.0)]).expect("keys");
    let options = SweepOptions::new(2.0, 0.5);
    // A rope of 4 cm, half a metre up and 2 m long, 0.85 m outside the right edge.
    let rope = plate(-0.02, 0.02, 2.0, 0.0);
    let beside = SectionPoint::right(0.85, 0.5);
    let laid = road.lay_at(&rope, (10.0, &beside), &deck(), &options);

    // At 10 m the edge is 4.2 m from the centre line, at 12 m 4.24 m.
    let (mut near, mut far) = (0, 0);
    for at in &laid.positions {
        let edge = 4.0 + 0.02 * -at[2];
        assert!((at[0] - edge - 0.85).abs() < 0.02 + 1.0e-5, "{at:?}");
        assert!((at[1] - 0.5).abs() < 1.0e-6);
        near += usize::from(at[2] == -10.0);
        far += usize::from((at[2] + 12.0).abs() < 1.0e-5);
    }
    assert!(near >= 2 && far >= 2);
}

// REQ-ASSET-041, criterion 10
#[test]
fn req_asset_041_what_reaches_beyond_the_band_is_carried_on() {
    let options = SweepOptions::new(2.0, 0.5);
    // A plate that goes a metre past the right edge of the road, and one past its end.
    let wide = straight().lay(&plate(3.0, 5.0, 1.0, 0.0), 10.0, &deck(), &options);
    assert!((area(&wide) - 2.0).abs() < 1.0e-4);
    let furthest = wide.positions.iter().map(|at| at[0]).fold(0.0, f32::max);
    assert_eq!(furthest, 5.0);
    let long = straight().lay(&plate(-0.5, 0.5, 2.0, 0.0), 99.0, &deck(), &options);
    assert!((area(&long) - 2.0).abs() < 1.0e-4);

    // A band without two points has nothing to lie on.
    let none = straight().lay(
        &plate(0.0, 1.0, 1.0, 0.0),
        0.0,
        &Band::new(vec![]),
        &options,
    );
    assert!(none.positions.is_empty() && none.indices.is_empty());
}
