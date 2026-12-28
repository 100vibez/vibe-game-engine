//! Tests of the transition from older probes (ADR-0140).

use super::*;

fn before(first_probe: u32) -> Option<(ProbeGridUniform, [ProbeVolumeUniform; MAX_VOLUMES])> {
    let mut grid: ProbeGridUniform = Zeroable::zeroed();
    grid.first_probe = first_probe;
    Some((grid, [Zeroable::zeroed(); MAX_VOLUMES]))
}

/// The weight in each frame after an arrival in frame 0 and arrivals at `again`.
fn weights(frames: u32, again: &[u32]) -> Vec<f32> {
    let mut transition = Transition::default();
    (0..frames)
        .map(|frame| {
            let began = frame == 0 || again.contains(&frame);
            transition.next_frame(began, before(frame).as_ref());
            transition.grids(&Zeroable::zeroed(), 8192).weight
        })
        .collect()
}

// ADR-0140: w = 0.6 (k + 1) / 29 for k = 0 to 28, then 0.6 + 0.4 (k − 28) / 90 up to 118.
#[test]
fn the_weight_follows_the_two_stages() {
    let close = |a: f32, b: f32| (a - b).abs() < 1e-6;
    assert!(close(weight(0), 0.6 / 29.0));
    assert!(close(weight(28), 0.6));
    assert!(close(weight(29), 0.6 + 0.4 / 90.0));
    assert!(close(weight(117), 0.6 + 0.4 * 89.0 / 90.0));
    assert!(close(weight(118), 1.0));
    let all: Vec<f32> = (0..200).map(weight).collect();
    assert!(all.windows(2).all(|pair| pair[0] <= pair[1]));
}

#[test]
fn an_arrival_starts_a_transition_of_118_frames() {
    let seen = weights(130, &[]);
    assert!(seen[..118].iter().all(|w| *w < 1.0));
    assert!(seen[118..].iter().all(|w| *w == 1.0));
    assert_eq!(seen[0], weight(0));
}

// ADR-0140: an arrival during a transition keeps the copy and the weight goes on; one after it
// ends starts a new one.
#[test]
fn arrivals_during_a_transition_keep_its_copy() {
    let mut transition = Transition::default();
    assert!(transition.next_frame(true, before(1).as_ref()));
    for frame in 1..118 {
        assert!(!transition.next_frame(true, before(100 + frame).as_ref()));
        let copy = transition.copy().expect("still running");
        assert_eq!((copy.k, copy.grid.first_probe), (frame, 1));
    }
    assert!(transition.next_frame(true, before(500).as_ref()));
    assert_eq!(
        transition.copy().map(|copy| copy.grid.first_probe),
        Some(500)
    );
    // With the same arrivals in every frame, the weights equal those of one arrival.
    assert_eq!(
        weights(130, &(1..130).collect::<Vec<_>>())[..118],
        weights(118, &[])[..]
    );
}

#[test]
fn without_older_probes_or_a_beginning_nothing_passes() {
    let mut transition = Transition::default();
    assert!(!transition.next_frame(true, None));
    assert!(!transition.next_frame(false, before(1).as_ref()));
    assert!(transition.copy().is_none());
    let grids = transition.grids(&Zeroable::zeroed(), 8192);
    // Surfaces read the shown set, whose states follow those of the copy.
    assert_eq!(
        (grids.weight, grids.old_states, grids.mixed),
        (1.0, 8192, 1)
    );
    assert!(transition.next_frame(true, before(1).as_ref()));
    transition.stop();
    assert!(transition.copy().is_none());
}

#[test]
fn the_grids_have_the_layout_of_the_shader() {
    assert_eq!(std::mem::size_of::<ProbeGrids>(), 480);
    assert_eq!(std::mem::offset_of!(ProbeGrids, old), 64);
    assert_eq!(std::mem::offset_of!(ProbeGrids, weight), 128);
    assert_eq!(std::mem::offset_of!(ProbeGrids, old_states), 132);
    assert_eq!(std::mem::offset_of!(ProbeGrids, exposure), 136);
    assert_eq!(std::mem::offset_of!(ProbeGrids, dark), 140);
    assert_eq!(std::mem::offset_of!(ProbeGrids, mixed), 144);
    assert_eq!(std::mem::offset_of!(ProbeGrids, at_once), 148);
    assert_eq!(std::mem::offset_of!(ProbeGrids, light_step), 152);
    assert_eq!(std::mem::offset_of!(ProbeGrids, share_step), 156);
    assert_eq!(std::mem::offset_of!(ProbeGrids, picture), 160);
    assert_eq!(std::mem::offset_of!(ProbeGrids, contrast), 164);
    assert_eq!(std::mem::offset_of!(ProbeGrids, arrived), 168);
    assert_eq!(std::mem::offset_of!(ProbeGrids, rounds), 176);
}

// Issue #1324: probes that stand at the same places are read as one set; probes that do not
// are read apart, since their numbers name other places.
#[test]
fn the_sets_are_mixed_only_where_their_probes_stand_at_the_same_places() {
    let (grid, volumes) = before(1).expect("a grid");
    let mixed = |change: &dyn Fn(&mut ProbeGridUniform, &mut [ProbeVolumeUniform; MAX_VOLUMES])| {
        let mut transition = Transition::default();
        transition.next_frame(true, Some(&(grid, volumes)));
        let (mut now, mut there) = (grid, volumes);
        change(&mut now, &mut there);
        assert!(!transition.compare_places(&now, &there, Some(&(grid, volumes))));
        transition.grids(&now, 8192).mixed == 1
    };
    assert!(mixed(&|_, _| {}));
    assert!(mixed(&|now, _| now.first_cell = [3, 0, -2]));
    assert!(!mixed(&|now, _| now.spacing = 1.5));
    assert!(!mixed(&|now, _| now.count = [4, 4, 5]));
    assert!(!mixed(&|now, _| now.volume_count = 1));
    assert!(!mixed(&|_, there| there[0].spacing = 0.5));
}

// ADR-0184: what was shown is a mix of both sets, and neither of them alone. Volumes that change
// again and again later do not start it anew: the passage has to end.
#[test]
fn a_transition_whose_sets_part_starts_anew_from_what_was_shown() {
    let (grid, volumes) = before(1).expect("a grid");
    let shown = Some((grid, volumes));
    let mut transition = Transition::default();
    transition.next_frame(true, shown.as_ref());
    assert!(!transition.compare_places(&grid, &volumes, shown.as_ref()));
    transition.next_frame(false, shown.as_ref());
    let mut others = volumes;
    others[0].spacing = 0.5;
    assert!(transition.compare_places(&grid, &others, shown.as_ref()));
    assert_eq!(transition.copy().expect("a copy").k, 0);
    for frame in 1..TRANSITION_FRAMES {
        transition.next_frame(false, shown.as_ref());
        others[0].spacing += 0.1;
        assert!(!transition.compare_places(&grid, &others, shown.as_ref()));
        assert_eq!(transition.copy().expect("a copy").k, frame);
    }
    transition.next_frame(false, shown.as_ref());
    assert!(transition.copy().is_none());
}

// ADR-0140: a grid that follows the view and moves during a transition keeps the number of the
// scene, so the transition goes on with its copy, frame by frame, to its end.
#[test]
fn a_grid_that_moves_during_a_transition_lets_it_go_on() {
    use crate::gi::{ProbeGrid, Schedule, ViewLine, VolumeLayout};
    let far = glam::Vec3::splat(1000.0);
    let mut grid = ProbeGrid::for_scene(-far, far, ViewLine::at(glam::Vec3::ZERO));
    let none = VolumeLayout::default();
    let mut schedule = Schedule::default();
    let mut transition = Transition::default();
    let mut last: Option<(ProbeGridUniform, [ProbeVolumeUniform; MAX_VOLUMES])> = None;
    let mut seen = Vec::new();
    for frame in 0..140u16 {
        if frame < 2 {
            // The first scene, then one that arrives.
            schedule.begin_anew(grid.probes(), false);
        } else if grid.follow(ViewLine::at(glam::Vec3::X * f32::from(frame) * 8.0)) {
            schedule.resume(grid.probes());
        }
        let uniform = schedule.next_frame(&grid, &none);
        let began = last.is_some_and(|(before, _)| before.scene != uniform.scene);
        transition.next_frame(began, last.as_ref());
        seen.push(transition.copy().map(|copy| copy.k));
        last = Some((uniform, none.uniform()));
    }
    assert_eq!(seen[0], None, "the first scene passes from nothing");
    let ks: Vec<u32> = seen[1..119].iter().map(|k| k.expect("going on")).collect();
    assert_eq!(ks, (0..118).collect::<Vec<u32>>());
    assert!(seen[119..].iter().all(Option::is_none));
}
