use glam::Vec3;

use super::*;

/// A check of a design sheet: a route and a station on it, and in the survey the origin
/// there, the point one metre to the driver's right, and a piece of a kit that stands there
/// with its place in the kit's own frame.
struct Sheet {
    route: (&'static str, bool),
    station: f64,
    origin: [f64; 2],
    one_metre_right: [f64; 2],
    piece: (DVec3, [f64; 2]),
}

/// Sheets 15, 16 and 17 of the designer, each with its drawing `axes.svg`. A sheet gives a
/// piece as metres across to the driver's right and metres along the road; in the frame of
/// a kit that is (-across, 0, along).
const SHEETS: [Sheet; 3] = [
    // The first chimney of the hall of `factory-4`, at across -10 and along -2.
    Sheet {
        route: (MAIN, true),
        station: 500.0,
        origin: [53.1866, 299.1557],
        one_metre_right: [53.0132, 298.1709],
        piece: (DVec3::new(10.0, 0.0, -2.0), [52.9510, 309.3510]),
    },
    // The red vat of the island of `vats-3`, at across -6.48 and along -4.58.
    Sheet {
        route: (CLOTH, false),
        station: 55.0,
        origin: [258.3288, 154.7499],
        one_metre_right: [257.3288, 154.7419],
        piece: (DVec3::new(6.48, 0.0, -4.58), [264.7719, 159.3816]),
    },
    // The first outer foot of the pier of `racks-4`, at across -10.18 and along -5.8.
    Sheet {
        route: (PLANK, false),
        station: 56.0,
        origin: [109.7345, -91.3421],
        one_metre_right: [109.5155, -90.3664],
        piece: (DVec3::new(10.18, 0.0, -5.8), [117.6228, -100.0051]),
    },
];

/// How far a point of the engine is from a point of the survey, on the plan, in metres.
fn off(point: DVec3, [x, z]: [f64; 2]) -> f64 {
    let surveyed = to_survey(point);
    (surveyed.x - x).hypot(surveyed.z - z)
}

#[test]
fn the_points_of_the_sheets_land_where_the_sheets_say() {
    for sheet in &SHEETS {
        let road = road(sheet.route.0, sheet.route.1);
        let site = Site::at(&road, sheet.station);
        let (piece, surveyed) = sheet.piece;
        let offs = [
            off(site.0.centre, sheet.origin),
            off(site.0.centre + site.0.right, sheet.one_metre_right),
            off(site.point(piece), surveyed),
        ];
        println!("station {}: off by {offs:.5?} m", sheet.station);
        // A few millimetres: the sheets round to a tenth of one.
        assert!(offs.iter().all(|off| *off < 0.003), "{offs:?}");
    }
}

#[test]
fn a_kit_is_placed_by_its_own_frame_without_a_mirror() {
    for sheet in &SHEETS {
        let road = road(sheet.route.0, sheet.route.1);
        let site = Site::at(&road, sheet.station);
        let (piece, surveyed) = sheet.piece;
        // The transform that an entity of the kit gets says the same as the sum, within
        // the rounding of its single numbers at some hundred metres from the origin.
        let placed = site
            .transform()
            .to_matrix()
            .transform_point3(piece.as_vec3());
        assert!(off(placed.as_dvec3(), surveyed) < 0.003);
        // +X of the kit is the driver's left: the other side from one metre to the right.
        let left = site
            .transform()
            .to_matrix()
            .transform_point3(Vec3::X)
            .as_dvec3();
        assert!((left - (site.0.centre - site.0.right)).length() < 1.0e-3);
    }
}

#[test]
fn without_the_turn_of_one_axis_a_piece_is_on_the_other_side_of_the_road() {
    // The same sums in the survey's own numbers, with the right of a right-handed frame:
    // what a reader does that takes the table as it stands.
    let rows: Vec<[f64; 6]> = MAIN.lines().skip(1).filter_map(row).collect();
    let at = |index: usize| DVec3::new(rows[index][1], 0.0, rows[index][3]);
    let forward = (at(1001) - at(999)).normalize();
    let right = forward.cross(DVec3::Y);
    let (piece, [x, z]) = SHEETS[0].piece;
    let placed = at(1000) - piece.x * right + piece.z * forward;
    let off = (placed.x - x).hypot(placed.z - z);
    assert!((off - 20.0).abs() < 0.01, "{off}");
}

/// The angle by which the road turns between two stations, about the up of the world: more
/// than zero to the left.
fn turned(road: &Road, from: f64, to: f64) -> f64 {
    let (from, to) = (road.frame(from).upright(), road.frame(to).upright());
    from.forward
        .cross(to.forward)
        .y
        .atan2(from.forward.dot(to.forward))
}

#[test]
fn the_first_bend_goes_left_as_on_the_plan() {
    // Sector painting 1: a left bend with the red tower inside, at 82 m.
    let road = road(MAIN, true);
    let degrees = turned(&road, 40.0, 100.0).to_degrees();
    assert!((degrees - 43.0).abs() < 1.5, "{degrees}");
    // And the road at 100 m is to the left of where the kart points at 40 m.
    let before = road.frame(40.0);
    assert!((road.frame(100.0).centre - before.centre).dot(before.right) < -10.0);
}

#[test]
fn the_lap_is_one_turn_to_the_right_as_on_the_plan() {
    let road = road(MAIN, true);
    let steps = 1_440;
    let turn: f64 = (0..steps)
        .map(|step| turned(&road, f64::from(step), f64::from(step + 1)))
        .sum();
    assert!((turn + std::f64::consts::TAU).abs() < 1.0e-6, "{turn}");
}

#[test]
fn the_two_turns_undo_each_other() {
    let point = DVec3::new(1.0, 2.0, 3.0);
    assert_eq!(to_engine(point), DVec3::new(1.0, 2.0, -3.0));
    assert_eq!(to_survey(to_engine(point)), point);
}
