use super::*;

/// The table of the deck kit of the repository. It is text, so a checkout without Git LFS
/// has it too.
fn table() -> String {
    let file = Path::new(kit::OWN).join("deck-5/section.json");
    std::fs::read_to_string(file).expect("the table of the deck kit")
}

/// The cut of the deck kit of the repository.
fn cut() -> Cut {
    Cut::read(&table()).expect("a table")
}

#[test]
fn the_lobes_of_the_scallops_point_to_the_middle_of_the_deck() {
    // On the picture the lobes are at 0.125 and the straight side at 0.25. Board 01 of the
    // designer binds: the straight side is at the edge of the deck, on both sides.
    let section = cut().section();
    let scallops: Vec<&Band> = section
        .bands
        .iter()
        .filter(|band| band.drawn && band.points.iter().any(|point| point.out == -0.35))
        .filter(|band| band.points.iter().any(|point| point.out == 0.0))
        .collect();
    assert_eq!(scallops.len(), 2);
    for band in scallops {
        let (first, last) = band.picture.expect("a part of the picture");
        let is_at_the_edge = band.points[0].out == 0.0;
        let (edge, inside) = if is_at_the_edge {
            (first, last)
        } else {
            (last, first)
        };
        assert_eq!((edge, inside), (0.25, 0.125));
    }
}

#[test]
fn the_table_of_the_deck_kit_is_read() {
    let cut = cut();
    assert_eq!(cut.every, 10.0);
    assert_eq!(cut.deck, [0.25, 0.88]);
    assert_eq!(cut.scallop, (0.35, [0.125, 0.25]));
    assert_eq!(cut.runoff, (0.6, [0.125, 0.01]));
    assert_eq!(cut.binding, [0.91, 0.986]);
}

#[test]
fn a_table_without_a_band_is_refused_and_the_band_is_named() {
    let without = table().replace("\"runoff\"", "\"verge\"");
    assert_eq!(Cut::read(&without), Err("no band of the runoff".into()));
    let without = table().replace("u_down", "v_down");
    assert_eq!(Cut::read(&without), Err("no u_down".into()));
    assert!(Cut::read("{}").is_err());
}

#[test]
fn the_dressed_track_has_the_ground_of_the_grey_one() {
    let road = track::road();
    let cut = cut();
    let grey = road.sweep(&track::section(), 2.0, track::GROUND_ROWS);
    let dressed = road.sweep(&cut.section(), 2.0, track::GROUND_ROWS);
    assert_eq!(dressed.ground, grey.ground);
    // And one material: the deck, the scallops, the strips and the rails share a picture.
    assert_eq!(dressed.drawn.keys().collect::<Vec<_>>(), [&0]);
}

#[test]
fn the_picture_meets_itself_at_the_start_line_and_each_band_has_its_part() {
    let road = track::road();
    let cut = cut();
    let options = SweepOptions::new(2.0, track::GROUND_ROWS)
        .with_picture_every(road.picture_length_near(10.0));
    let swept = road.sweep_with(&cut.section(), &options);
    assert_eq!(swept.picture_break, 0.0);
    // Across, nothing is outside the parts that the table gives: from the strip at 0.01 to
    // the binding at 0.986.
    let drawn = &swept.drawn[&0];
    let across = |uv: &[f32; 2]| uv[0];
    let least = drawn.uvs.iter().map(across).fold(f32::MAX, f32::min);
    let most = drawn.uvs.iter().map(across).fold(f32::MIN, f32::max);
    assert!((least - 0.01).abs() < 1.0e-6 && (most - 0.986).abs() < 1.0e-6);
}

#[test]
fn a_small_machine_draws_fewer_rows_and_wider_lanes() {
    assert_eq!(
        Detail::of("mid"),
        Detail {
            rows: 1.0,
            lanes: None
        }
    );
    assert_eq!(
        Detail::of("low"),
        Detail {
            rows: 2.0,
            lanes: Some(4.0)
        }
    );
    let road = track::road();
    let section = cut().section();
    let triangles = |detail: Detail| {
        let options = SweepOptions::new(detail.rows, track::GROUND_ROWS);
        let options = detail
            .lanes
            .map_or(options, |lanes| options.with_lanes(lanes));
        road.sweep_with(&section, &options).drawn[&0].indices.len() / 3
    };
    // In each 10 m of track, mid has 10 rows of 26 strips and low 5 rows of 16: 14 or 4
    // lanes of the deck, two bands of scallops, two strips, and the two rails with their
    // sides. The deck kit allows 560 and 140 triangles for what is not rail.
    assert_eq!(triangles(Detail::of("mid")), 144 * 10 * 26 * 2);
    assert_eq!(triangles(Detail::of("low")), 144 * 5 * 16 * 2);
}
