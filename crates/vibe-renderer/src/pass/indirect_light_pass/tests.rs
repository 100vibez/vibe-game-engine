//! The decisions of the pass that need no GPU (ADR-0140).

use super::*;
use crate::gi::ViewLine;

/// A scene being prepared that is ready, or that fails.
fn prepared(fails: bool) -> Option<JoinHandle<Bvh>> {
    let handle = std::thread::spawn(move || {
        assert!(!fails, "a preparation that fails, for the test");
        Bvh::new(Vec::new())
    });
    while !handle.is_finished() {
        std::thread::yield_now();
    }
    Some(handle)
}

// A scene that arrives while the hold is on waits, and is taken once it is off.
#[test]
fn a_scene_prepared_while_held_waits_for_the_end_of_the_hold() {
    let mut coming = prepared(false);
    let mut outdated = false;
    assert!(take_prepared(&mut coming, true, &mut outdated).is_none());
    assert!(
        coming.is_some() && !outdated,
        "it waits, and is not prepared again"
    );
    assert!(take_prepared(&mut coming, false, &mut outdated).is_some());
    assert!(coming.is_none() && !outdated);
}

// A failed preparation is prepared again, rather than leaving the probes with the old scene
// and at rest.
#[test]
fn a_failed_preparation_is_prepared_again() {
    let mut coming = prepared(true);
    let mut outdated = false;
    assert!(take_prepared(&mut coming, false, &mut outdated).is_none());
    assert!(coming.is_none() && outdated);
}

// A grid that follows the view and has moved keeps its place when a scene with the same
// corners arrives; other corners lay it anew.
#[test]
fn a_grid_that_follows_the_view_keeps_its_place_while_the_corners_stay() {
    let far = Vec3::splat(1000.0);
    let corners = Some((-far, far));
    let view = ViewLine::at(Vec3::ZERO);
    let mut grid = ProbeGrid::for_scene(-far, far, view);
    assert!(grid.follows());
    let moved = ViewLine::at(Vec3::X * 40.0);
    assert!(grid.follow(moved));
    let again = grid_for(corners, (corners, Some(grid)), view);
    assert_eq!(again, Some(grid), "the moved grid is kept");
    let other = Some((-far, far * 2.0));
    let laid = grid_for(other, (corners, Some(grid)), view);
    assert_ne!(laid, Some(grid));
    assert_eq!(grid_for(None, (corners, Some(grid)), view), None);
}
