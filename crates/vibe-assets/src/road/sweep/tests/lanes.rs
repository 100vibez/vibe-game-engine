//! Lanes, and where a picture lies on a road (REQ-ASSET-040).

use glam::Vec3;

use super::{ring, straight};
use crate::road::{Band, GroundMesh, Keys, Road, Section, SectionPoint, SweepOptions};

/// A road of 100 m that is 12 m wide and leans from level to 20 degrees.
fn leaning() -> Road {
    let mut road = straight();
    road.width = Keys::constant(12.0);
    road.bank = Keys::new(vec![(0.0, 0.0), (100.0, 20.0)]).expect("keys");
    road
}

/// How far the ground is from the smooth road in the middle of a quad, at most, in metres.
///
/// A quad of the sweep is two triangles that share one of its two diagonals. Where its two
/// ends do not lean alike it is not flat, and the middle of that diagonal is not where the
/// middle of the four corners is.
fn fold(ground: &GroundMesh) -> f32 {
    let corner = |index: u32| Vec3::from(ground.positions[index as usize]);
    let folds = ground.indices.chunks(2).map(|quad| {
        let [left, right, far_right] = quad[0].map(corner);
        let far_left = corner(quad[1][2]);
        let middle = (left + right + far_right + far_left) / 4.0;
        ((left + far_right) / 2.0).distance(middle)
    });
    folds.fold(0.0, f32::max)
}

// REQ-ASSET-040, criterion 1
#[test]
fn req_asset_040_a_deck_has_lanes_of_a_metre_when_nothing_is_asked() {
    let swept = straight().sweep(&Section::deck(), 2.0, 0.5);

    // 8 m across are 8 lanes: 9 corners in each of 201 rows, 16 triangles between two rows.
    let ground = &swept.ground[&0];
    assert_eq!((ground.positions.len(), ground.indices.len()), (1809, 3200));
    for lane in 0..9 {
        let x = lane as f32 - 4.0;
        assert_eq!(ground.positions[lane], [x, 0.0, 0.0]);
    }
    // What is drawn has the same lanes in its own rows.
    let drawn = &swept.drawn[&0];
    assert_eq!(
        (drawn.positions.len(), drawn.indices.len()),
        (51 * 9, 50 * 48)
    );
    assert_eq!(drawn.uvs[9 * 28 + 3], [3.0, 56.0]);
}

// REQ-ASSET-040, criterion 2
#[test]
fn req_asset_040_lanes_can_be_wider_narrower_or_off() {
    let corners_in_a_row = |options: SweepOptions| {
        let swept = straight().sweep_with(&Section::deck(), &options);
        swept.ground[&0].positions.len() / 201
    };
    let options = SweepOptions::new(2.0, 0.5);
    assert_eq!(corners_in_a_row(options.without_lanes()), 2);
    assert_eq!(corners_in_a_row(options.with_lanes(3.0)), 4);
    assert_eq!(corners_in_a_row(options.with_lanes(0.5)), 17);
    // A stretch that is narrower than a lane stays one: the grass of half a metre.
    let grass = vec![SectionPoint::right(0.0, 0.0), SectionPoint::right(0.5, 0.0)];
    let section = Section::default().with(Band::new(grass));
    let swept = straight().sweep(&section, 2.0, 0.5);
    assert_eq!(swept.ground[&0].positions.len(), 201 * 2);
}

// REQ-ASSET-040, criterion 3
#[test]
fn req_asset_040_lanes_keep_the_ground_on_a_road_whose_lean_changes() {
    let road = leaning();
    let options = SweepOptions::new(2.0, 0.5);

    // From edge to edge a quad of half a metre is folded by 5 mm in its middle.
    let without = road.sweep_with(&Section::deck(), &options.without_lanes());
    let wide = fold(&without.ground[&0]);
    assert!((wide - 0.0052).abs() < 0.0003, "{wide}");
    // With lanes of a metre the fold is a twelfth of that.
    let with = road.sweep_with(&Section::deck(), &options);
    let narrow = fold(&with.ground[&0]);
    assert!(narrow < 0.0005, "{narrow}");
    // The edges of the road are where they were: the lanes add corners between them.
    let (plain, cut) = (&without.ground[&0].positions, &with.ground[&0].positions);
    for row in 0..201 {
        assert_eq!(plain[row * 2], cut[row * 13]);
        assert_eq!(plain[row * 2 + 1], cut[row * 13 + 12]);
    }
}

// REQ-ASSET-040, criterion 4
#[test]
fn req_asset_040_a_road_that_gets_wider_has_as_many_lanes_in_every_row() {
    let mut road = straight();
    road.width = Keys::new(vec![(0.0, 8.0), (100.0, 11.5)]).expect("keys");
    let swept = road.sweep(&Section::deck(), 5.0, 0.5);

    // 12 lanes for the widest row, in the ground and in what is drawn.
    let (ground, drawn) = (&swept.ground[&0], &swept.drawn[&0]);
    assert_eq!(ground.positions.len(), 201 * 13);
    assert_eq!(drawn.positions.len(), 21 * 13);
    // In the first row they are 8/12 m wide, in the last one 11.5/12 m.
    let wide = |row: usize| ground.positions[row * 13 + 1][0] - ground.positions[row * 13][0];
    assert!((wide(0) - 8.0 / 12.0).abs() < 1.0e-5);
    assert!((wide(200) - 11.5 / 12.0).abs() < 1.0e-5);
}

// REQ-ASSET-040, criterion 5
#[test]
fn req_asset_040_a_band_has_its_part_of_a_picture_across() {
    let mut road = straight();
    road.width = Keys::new(vec![(0.0, 8.0), (100.0, 12.0)]).expect("keys");
    let deck = vec![SectionPoint::left(0.0, 0.0), SectionPoint::right(0.0, 0.0)];
    let section = Section::default().with(Band::new(deck).textured(0.25, 0.75));
    let swept = road.sweep_with(&section, &SweepOptions::new(50.0, 50.0).with_lanes(4.0));

    // Three lanes for 12 m. In every row the picture goes from a quarter to three quarters,
    // however wide the row is.
    let drawn = &swept.drawn[&0];
    for row in 0..3 {
        let across: Vec<f32> = (0..4).map(|point| drawn.uvs[row * 4 + point][0]).collect();
        let wanted = [0.25, 0.25 + 0.5 / 3.0, 0.25 + 1.0 / 3.0, 0.75];
        for (is, wanted) in across.iter().zip(wanted) {
            assert!((is - wanted).abs() < 1.0e-6, "row {row}: {across:?}");
        }
    }
    // Without a part the picture lies in metres: 10 m across in the row half way.
    let swept = road.sweep_with(
        &Section::deck(),
        &SweepOptions::new(50.0, 50.0).without_lanes(),
    );
    assert!((swept.drawn[&0].uvs[3][0] - 10.0).abs() < 1.0e-5);
}

// REQ-ASSET-040, criterion 6
#[test]
fn req_asset_040_a_picture_repeats_along_the_road_by_a_length() {
    let options = SweepOptions::new(2.0, 0.5).without_lanes();
    let swept = straight().sweep_with(&Section::deck(), &options.with_picture_every(10.0));
    // Row 28 is at 56 m: 5.6 repeats.
    assert!((swept.drawn[&0].uvs[57][1] - 5.6).abs() < 1.0e-6);
    assert_eq!(swept.picture_break, 0.0);
}

// REQ-ASSET-040, criterion 7
#[test]
fn req_asset_040_a_picture_meets_itself_at_the_start_of_a_closed_road() {
    let road = ring();
    let length = road.line.length();
    let options = SweepOptions::new(2.0, 0.5).without_lanes();

    // About 10 m: the nearest length that fits a whole number of times.
    let fitted = road.picture_length_near(10.0);
    let repeats = (length / 10.0).round();
    assert!((fitted - length / repeats).abs() < 1.0e-12);
    let swept = road.sweep_with(&Section::deck(), &options.with_picture_every(fitted));
    assert_eq!(swept.picture_break, 0.0);
    let last = swept.drawn[&0].uvs.last().expect("a corner")[1];
    assert!((f64::from(last) - repeats).abs() < 1.0e-4, "{last}");

    // 10 m itself does not fit, and the sweep says by how much of a repeat.
    let swept = road.sweep_with(&Section::deck(), &options.with_picture_every(10.0));
    let missing = (length / 10.0 - repeats).abs();
    assert!(missing > 0.01 && (swept.picture_break - missing).abs() < 1.0e-12);
}
