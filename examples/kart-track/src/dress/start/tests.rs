//! The start of the lap: the lamps and the feet of the arch, and the marks of the grid, are
//! where the sheet of the start has them in the survey.

use glam::DVec3;
use vibe_engine::assets::road::{DrawnMesh, SweepOptions};

use super::{at_the_line, to_lay, Start, LAMP};
use crate::kit::{self, Kit};
use crate::survey::{self, Site};
use crate::track;

fn start(tier: &str) -> Start {
    Start::find(std::path::Path::new(kit::OWN), tier).expect("the grid kit")
}

/// How far a point of the engine is from a point of the survey, in metres.
fn off(found: DVec3, [x, y, z]: [f64; 3]) -> f64 {
    survey::to_survey(found).distance(DVec3::new(x, y, z))
}

#[test]
fn the_green_lamp_is_at_the_right_of_the_driver_as_on_the_sheet() {
    let start = start("mid");
    let site = Site::at(&track::road(), 0.0);
    let lamps = start.placed.parts.iter().filter(|part| part.role == LAMP);
    let lamps: Vec<_> = lamps.collect();
    // The sheet of the start, grid.csv: red 1, red 2, red 3 and green, from the driver's
    // left to the right, 5.84 m over the line.
    let sheet = [
        ("lens0", [-1.85044, 5.84, -0.78766]),
        ("lens1", [-0.57074, 5.84, -0.62497]),
        ("lens2", [0.70896, 5.84, -0.46228]),
        ("lens3", [1.98866, 5.84, -0.29959]),
    ];
    assert_eq!(lamps.len(), 4);
    for (lamp, (name, at)) in lamps.iter().zip(sheet) {
        assert_eq!(lamp.name, name);
        let found = site.point(lamp.pivot.as_dvec3());
        assert!(off(found, at) < 0.003, "{name} is {} m off", off(found, at));
    }
    // The one green lamp has its own model, and it is the one at the driver's right: a
    // kit has +X at the left.
    let green = lamps.iter().find(|lamp| lamp.file.contains("lens3"));
    assert!(green.is_some_and(|lamp| lamp.pivot.x < -1.9));
    let reds = lamps.iter().filter(|lamp| lamp.file.contains("lens0"));
    assert_eq!(reds.count(), 3);
}

#[test]
fn only_the_lamps_change_places_and_the_marks_are_not_placed() {
    let list = format!("{}/grid-6/mid/parts.json", kit::OWN);
    let list = std::fs::read_to_string(list).expect("the list of the grid kit");
    let kit = Kit::read(&list).expect("a list");
    let placed = at_the_line(kit.clone());
    assert_eq!(placed.parts.len(), kit.parts.len() - 1);
    assert!(placed.parts.iter().all(|part| part.role != "grid"));
    for part in placed.parts.iter().filter(|part| part.role != LAMP) {
        assert!(kit.parts.contains(part), "{} moved", part.name);
    }
    // The four places are the four of the kit.
    let places = |kit: &Kit| {
        let lamps = kit.parts.iter().filter(|part| part.role == LAMP);
        let mut places: Vec<f32> = lamps.map(|part| part.pivot.x).collect();
        places.sort_by(f32::total_cmp);
        places
    };
    assert_eq!(places(&placed), places(&kit));
}

#[test]
fn the_feet_of_the_arch_stand_where_the_sheet_has_them() {
    let site = Site::at(&track::road(), 0.0);
    // 8.60 m to either side of the line, at the height of the road.
    for (x, at) in [
        (8.6, [-8.53133, 0.0, -1.0846]),
        (-8.6, [8.53133, 0.0, 1.0846]),
    ] {
        let found = site.point(DVec3::new(x, 0.0, 0.0));
        assert!(off(found, at) < 0.003, "{} m off", off(found, at));
    }
}

#[test]
fn a_mark_of_the_grid_lies_on_its_slot_of_the_sheet() {
    let (road, start) = (track::road(), start("mid"));
    let options = SweepOptions::new(1.0, track::GROUND_ROWS);
    // A small mark as the kit would have it at the middle of slot 1 and of slot 8: 3 m and
    // 15 m before the line, 2.1 m to the left and to the right, 4 mm over the road.
    let sheet = [
        ([2.1, 0.004, -3.0], [-1.69208, 0.16093, -3.24653]),
        ([-2.1, 0.004, -15.0], [4.26619, 1.22397, -14.38619]),
    ];
    for ([x, y, z], [sx, sy, sz]) in sheet {
        let corners = [[x, y, z], [x + 0.01, y, z], [x, y, z + 0.01]];
        let mark = Start {
            paint: DrawnMesh {
                positions: corners.map(to_lay).to_vec(),
                normals: vec![[0.0, 1.0, 0.0]; 3],
                uvs: vec![[0.0; 2]; 3],
                indices: vec![0, 1, 2],
            },
            ..start.clone()
        };
        let laid = mark.laid(&road, &options);
        let nearest = laid.positions.iter().map(|at| {
            let at = glam::Vec3::from(*at).as_dvec3();
            // The sheet has the road there; the mark is 4 mm over it.
            off(at, [sx, sy + 0.004, sz])
        });
        let nearest = nearest.fold(f64::INFINITY, f64::min);
        assert!(nearest < 0.01, "{nearest} m off");
    }
}

#[test]
fn the_marks_are_laid_before_the_line_from_edge_to_edge() {
    let (road, start) = (track::road(), start("low"));
    // As the kit has them: 14 m wide, from 16 m before the line to half a metre after.
    let reach = |axis: usize| {
        let along = start.paint.positions.iter().map(|at| at[axis]);
        along.fold((f32::MAX, f32::MIN), |(low, high), at| {
            (low.min(at), high.max(at))
        })
    };
    assert_eq!(
        (reach(0), reach(1), reach(2)),
        ((-7.0, 7.0), (0.004, 0.004), (-0.5, 16.0))
    );
    let options = SweepOptions::new(2.0, track::GROUND_ROWS).with_lanes(4.0);
    let laid = start.laid(&road, &options);
    // Cut at the rows and lanes of the road, so there are more triangles than in the kit.
    assert!(laid.indices.len() > start.paint.indices.len());
    let line = road.frame(0.0);
    for at in &laid.positions {
        let from_the_line = glam::Vec3::from(*at).as_dvec3() - line.centre;
        assert!(from_the_line.length() < 18.0, "{from_the_line}");
    }
}
