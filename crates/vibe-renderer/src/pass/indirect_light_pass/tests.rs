//! The decisions of the pass that need no GPU (ADR-0140).

use super::*;
use crate::gi::ViewLine;

/// A scene being prepared that is ready, or that fails.
fn prepared(fails: bool) -> Option<JoinHandle<Traced>> {
    let handle = std::thread::spawn(move || {
        assert!(!fails, "a preparation that fails, for the test");
        ToTrace {
            triangles: Vec::new(),
            owners: Vec::new(),
        }
        .build()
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

/// One frame of the probes as the pass plans and measures it.
#[derive(Debug, Clone, Copy)]
struct Measured {
    frame: ProbeGridUniform,
    /// Whether the probes began anew in it, and whether they follow arrivals after it.
    began: bool,
    following: bool,
}

/// Plans and measures `frames` frames of a room of 6 × 3 × 6 m, with scenes of the rays that
/// arrive in `scenes`, as the pass does: the plan, the schedule, then the transition.
fn measured(frames: u32, scenes: &[u32]) -> Vec<Measured> {
    let grid = ProbeGrid::for_scene(
        Vec3::new(-3.0, 0.0, -3.0),
        Vec3::new(3.0, 3.0, 3.0),
        ViewLine::at(Vec3::ZERO),
    );
    // More probes than the 1024 measured in a frame, so that an arrival can come while the
    // next probe in turn is not the first.
    assert!(grid.probes() > 1024, "more than a frame of probes");
    let volumes = VolumeLayout::default();
    let mut schedule = Schedule::default();
    let mut arrivals = Arrivals::default();
    let mut transition = Transition::default();
    let mut before: Option<(ProbeGridUniform, [ProbeVolumeUniform; MAX_VOLUMES])> = None;
    (0..frames)
        .map(|index| {
            let changes = (scenes.contains(&index), false, false, false);
            let running = transition.copy().is_some();
            let planned = (&mut schedule, &mut arrivals);
            plan(planned, (grid.probes(), 0), running, changes);
            let frame = schedule.next_frame(&grid, &volumes);
            let began = before.is_some_and(|(last, _)| last.scene != frame.scene);
            transition.next_frame(began, before.as_ref());
            before = Some((frame, volumes.uniform()));
            let following = arrivals.following();
            Measured {
                frame,
                began,
                following,
            }
        })
        .collect()
}

/// The frames from `from` on in which the probes began anew.
fn began_anew(seen: &[Measured], from: u32) -> Vec<u32> {
    (0u32..)
        .zip(seen)
        .filter(|(index, measured)| *index >= from && measured.began)
        .map(|(index, _)| index)
        .collect()
}

// REQ-RND-080, ADR-0140: a first arrival that did not begin from the first probe begins anew
// once more from it, once each probe was measured (part 1).
#[test]
fn req_rnd_080_a_first_arrival_begins_anew_once_more_from_the_first_probe() {
    let seen = measured(60, &[0, 40]);
    assert_ne!(seen[40].frame.first_probe, 0, "not from the first probe");
    let again = began_anew(&seen, 41);
    assert_eq!(again.len(), 1);
    assert_eq!(seen[again[0] as usize].frame.first_probe, 0);
}

// REQ-RND-080, ADR-0140 amended: a following arrival keeps the history of the probes and
// takes back the second beginning from the first probe. The probes begin anew once, from the
// first probe, when the transition of the first arrival has ended, and cannot rest before.
#[test]
fn req_rnd_080_a_following_arrival_keeps_the_history_and_begins_once_from_the_first_probe() {
    let seen = measured(200, &[0, 40, 41]);
    let (first, next) = (seen[40].frame, seen[41].frame);
    assert_eq!(next.scene, first.scene, "the history is kept");
    assert_ne!(
        next.light, first.light,
        "and measured again, as for the light"
    );
    // The transition of frame 40 is read in frames 40 to 157.
    assert_eq!(began_anew(&seen, 41), vec![159]);
    assert_eq!(seen[159].frame.first_probe, 0);
    assert!(seen[41..159].iter().all(|measured| measured.following));
    assert!(!seen[159].following);
}

// REQ-RND-105, issue #1427: a new scene of the rays can have other rounds. Each probe has to count
// its measurements from the change on then (`averaged`, `probe_update.wgsl`), whatever else
// changes in the frame, and whether or not the scene is followed.
#[test]
fn req_rnd_105_a_new_scene_always_has_a_new_number_of_the_light() {
    let grid = ProbeGrid::for_scene(-Vec3::ONE, Vec3::ONE, ViewLine::at(Vec3::ZERO));
    let volumes = VolumeLayout::default();
    // Arrivals one soon after another, and after a long quiet time.
    for quiet in [1, 7, 500] {
        for others in 0..16 {
            let [volume, light, moved, transition] = [1, 2, 4, 8].map(|bit| others & bit != 0);
            let (mut schedule, mut arrivals) = (Schedule::default(), Arrivals::default());
            let mut last = schedule.next_frame(&grid, &volumes).light;
            for frame in 0..1_100 {
                let scene = frame % quiet == 0;
                let changes = (scene, scene && volume, scene && light, scene && moved);
                let planned = (&mut schedule, &mut arrivals);
                plan(planned, (grid.probes(), 0), transition, changes);
                let now = schedule.next_frame(&grid, &volumes).light;
                assert!(!scene || now != last, "{quiet}, {others}: frame {frame}");
                last = now;
            }
        }
    }
}

// REQ-RND-080, ADR-0140 amended: probes that follow arrivals do not rest, even when the rest
// of them would.
#[test]
fn req_rnd_080_probes_that_follow_arrivals_do_not_rest() {
    let schedule = Schedule::default();
    let mut arrivals = Arrivals::default();
    assert!(rests(&schedule, false, false, &arrivals));
    arrivals.next_frame(true, false, false);
    assert!(rests(&schedule, false, false, &arrivals), "a first arrival");
    arrivals.next_frame(true, false, false);
    assert!(arrivals.following());
    assert!(!rests(&schedule, false, false, &arrivals));
    arrivals.forget();
    assert!(rests(&schedule, false, false, &arrivals));
    assert!(!rests(&schedule, true, false, &arrivals));
    assert!(!rests(&schedule, false, true, &arrivals));
}

// ADR-0140: places without a probe of use stay dark until each probe was measured often enough
// to be moved out of the walls, counted anew when the probes get other places.
#[test]
fn the_probes_of_another_scene_are_fresh_until_each_can_be_of_use() {
    let frames = |moved_in: Option<u32>| {
        let mut fresh = Fresh::Measuring(0);
        let mut frame = 0;
        while fresh != Fresh::Done {
            fresh.next_frame(1024, 2048, moved_in == Some(frame));
            frame += 1;
            assert!(frame < 100, "the wait ends");
        }
        frame
    };
    // Two frames for each of the six rounds; the frame after them is the first that is done.
    assert_eq!(frames(None), 13);
    assert_eq!(frames(Some(5)), 18);
}
