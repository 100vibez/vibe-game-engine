//! Tests of the grid and of the order of measuring.

use super::*;

fn covers(grid: &ProbeGrid, point: Vec3) -> bool {
    let place = point / grid.spacing - grid.first_cell.as_vec3();
    place.cmpge(Vec3::ZERO).all() && place.cmple((grid.count - 1).as_vec3()).all()
}

#[test]
fn a_grid_covers_its_scene() {
    for size in [
        Vec3::new(1.0, 1.0, 1.0),
        Vec3::new(36.0, 16.0, 22.0),
        Vec3::new(30.0, 0.1, 30.0),
    ] {
        let min = Vec3::new(-3.0, 1.0, 7.0);
        let grid = ProbeGrid::for_scene(min, min + size, ViewLine::at(Vec3::ZERO));
        assert!(grid.probes() <= MAX_PROBES, "{grid:?}");
        assert!(covers(&grid, min) && covers(&grid, min + size), "{grid:?}");
    }
}

#[test]
fn the_grid_of_a_large_scene_follows_the_camera() {
    let eye = Vec3::new(300.0, 2.0, 0.0);
    let far = Vec3::splat(1000.0);
    let mut grid = ProbeGrid::for_scene(-far, far, ViewLine::at(eye));
    assert!(grid.probes() <= MAX_PROBES);
    assert!(covers(&grid, eye) && !covers(&grid, Vec3::ZERO));
    assert!(!grid.follow(ViewLine::at(eye + Vec3::X * 0.1)));
    assert!(grid.follow(ViewLine::at(Vec3::ZERO)));
    assert!(covers(&grid, Vec3::ZERO) && !covers(&grid, eye));
}

#[test]
fn every_probe_is_measured_and_then_the_grid_rests() {
    let grid = ProbeGrid::for_scene(
        Vec3::ZERO,
        Vec3::new(36.0, 16.0, 22.0),
        ViewLine::at(Vec3::ZERO),
    );
    let mut schedule = Schedule::default();
    assert!(schedule.rests());
    schedule.restart(grid.probes());
    let mut measured = vec![0; grid.probes() as usize];
    while !schedule.rests() {
        let frame = schedule.next_frame(&grid, &VolumeLayout::default());
        for slot in 0..frame.update_count {
            measured[((frame.first_probe + slot) % grid.probes()) as usize] += 1;
        }
    }
    assert!(measured.iter().all(|count| *count >= ROUNDS - 1));
    assert_eq!(
        schedule
            .next_frame(&grid, &VolumeLayout::default())
            .update_count,
        0
    );
}

// REQ-RND-066, criterion 4
#[test]
fn after_a_move_only_the_new_cells_begin_anew() {
    let far = Vec3::splat(1000.0);
    let mut grid = ProbeGrid::for_scene(-far, far, ViewLine::at(Vec3::ZERO));
    let mut schedule = Schedule::default();
    schedule.restart(grid.probes());
    let before = schedule.next_frame(&grid, &VolumeLayout::default()).epoch;
    while !schedule.rests() {
        schedule.next_frame(&grid, &VolumeLayout::default());
    }
    assert!(grid.follow(ViewLine::at(Vec3::X * 10.0)));
    schedule.resume(grid.probes());
    assert!(!schedule.rests());
    // The probes keep what they measured: the epoch is the same.
    assert_eq!(
        schedule.next_frame(&grid, &VolumeLayout::default()).epoch,
        before
    );
}

// REQ-SCENE-045: a new scene is shown once each of its probes was measured often enough.
#[test]
fn rounds_are_counted_from_the_last_beginning_until_the_probes_rest() {
    let grid = ProbeGrid::for_scene(
        Vec3::ZERO,
        Vec3::new(30.0, 6.0, 30.0),
        ViewLine::at(Vec3::ZERO),
    );
    let (probes, volumes) = (grid.probes(), VolumeLayout::default());
    let mut schedule = Schedule::default();
    assert_eq!(
        schedule.rounds(probes),
        u32::MAX,
        "nothing is to be measured"
    );
    schedule.begin_anew(probes, true);
    assert_eq!(schedule.rounds(probes), 0);
    let mut measured = 0;
    while measured < 3 * probes {
        measured += schedule.next_frame(&grid, &volumes).update_count;
    }
    assert_eq!(schedule.rounds(probes), 3);
    schedule.restart(probes);
    assert_eq!(
        schedule.rounds(probes),
        3,
        "a change of the light keeps the count"
    );

    // From the middle: the probes begin anew once more, so the round before does not count.
    schedule.next_frame(&grid, &volumes);
    schedule.begin_anew(probes, false);
    while schedule.again.is_some() {
        assert_eq!(schedule.rounds(probes), 0);
        schedule.next_frame(&grid, &volumes);
    }
    while !schedule.rests() {
        schedule.next_frame(&grid, &volumes);
    }
    assert_eq!(schedule.rounds(probes), u32::MAX);
}

// REQ-RND-071: the measurements of each probe are counted from the change of the scene,
// whatever the light does, so that its rays keep turning while the light changes in
// every frame.
#[test]
fn measurements_are_counted_from_the_change_of_the_scene() {
    let grid = ProbeGrid::for_scene(
        Vec3::ZERO,
        Vec3::new(36.0, 16.0, 22.0),
        ViewLine::at(Vec3::ZERO),
    );
    let mut schedule = Schedule::default();
    schedule.begin_anew(grid.probes(), false);
    for _ in 0..3 {
        schedule.next_frame(&grid, &VolumeLayout::default());
    }
    schedule.restart(grid.probes());
    let after_light = schedule.next_frame(&grid, &VolumeLayout::default());
    assert_eq!(after_light.measured, 3 * PROBES_PER_FRAME);
    assert_eq!(after_light.scene_first, 0);
    assert_ne!(after_light.epoch, after_light.scene_epoch);

    schedule.begin_anew(grid.probes(), false);
    let after_scene = schedule.next_frame(&grid, &VolumeLayout::default());
    assert_eq!(after_scene.measured, 0);
    assert_eq!(after_scene.scene_first, after_scene.first_probe);
    assert_eq!(after_scene.epoch, after_scene.scene_epoch);
}

/// A grid as large as the room of REQ-RND-080, whose probes do not fill whole frames.
fn room_grid() -> ProbeGrid {
    let grid = ProbeGrid::for_scene(
        Vec3::new(-3.5, -0.5, -3.5),
        Vec3::new(3.5, 3.5, 3.5),
        ViewLine::at(Vec3::ZERO),
    );
    assert!(grid.probes() > PROBES_PER_FRAME && !grid.probes().is_multiple_of(PROBES_PER_FRAME));
    grid
}

/// The probes that a frame measures.
fn measured_by(frame: &ProbeGridUniform, probes: u32) -> impl Iterator<Item = u32> + '_ {
    (0..frame.update_count).map(move |slot| (frame.first_probe + slot) % probes)
}

/// Two volumes of probes beside the room grid.
fn two_volumes() -> VolumeLayout {
    use crate::gi::VolumePlace;
    let place = |x: f32| VolumePlace {
        center: Vec3::new(x, 1.0, 0.0),
        half_size: Vec3::splat(0.5),
        spacing: 0.5,
    };
    let layout = VolumeLayout::lay_out(
        &[place(-1.0), place(1.0)],
        Vec3::ZERO,
        &VolumeLayout::default(),
    );
    assert!(
        layout.volumes().len() == 2 && layout.probes() > 0,
        "{layout:?}"
    );
    layout
}

/// The longest run of frames in which some probe was not measured, while a scene arrives
/// before every frame. `volumes_changed` says each arrival changed the volumes too, which
/// makes it begin from the first probe.
fn longest_wait(
    grid: &ProbeGrid,
    volumes: &VolumeLayout,
    frames: u32,
    volumes_changed: bool,
) -> u32 {
    let probes = grid.probes() + volumes.probes();
    let mut schedule = Schedule::default();
    let mut last = vec![0_u32; probes as usize];
    let mut longest = 0;
    for frame in 1..=frames {
        schedule.begin_anew(probes, volumes_changed);
        for probe in measured_by(&schedule.next_frame(grid, volumes), probes) {
            last[probe as usize] = frame;
        }
        let waited = last.iter().map(|seen| frame - seen).max().unwrap_or(0);
        longest = longest.max(waited);
    }
    longest
}

// ADR-0140, part 1: scenes that arrive in every frame, as while content loads, do not keep
// any probe from being measured.
#[test]
fn every_probe_is_measured_while_scenes_arrive_in_every_frame() {
    let grid = room_grid();
    let none = VolumeLayout::default();
    let round = grid.probes().div_ceil(PROBES_PER_FRAME);
    assert!(longest_wait(&grid, &none, 130, false) < round);
    // Beginning every arrival from the first probe would starve the others.
    assert!(longest_wait(&grid, &none, 130, true) >= 129);
}

// ADR-0140, part 1: the same with volumes whose layout stays as it is. The order of
// measuring, volumes first (ADR-0119), goes on turning.
#[test]
fn every_probe_is_measured_while_scenes_arrive_with_the_same_volumes() {
    let grid = room_grid();
    let volumes = two_volumes();
    let probes = grid.probes() + volumes.probes();
    assert!(!probes.is_multiple_of(PROBES_PER_FRAME));
    let round = probes.div_ceil(PROBES_PER_FRAME);
    assert!(longest_wait(&grid, &volumes, 130, false) < round);
    // Beginning with the volumes at every arrival, as before ADR-0140, would starve the
    // probes after the first 1,024.
    assert!(longest_wait(&grid, &volumes, 130, true) >= 129);
}

// ADR-0119 and ADR-0140: a change of the volumes begins with them, and is not begun
// again; a later arrival with the same volumes goes on in turn.
#[test]
fn a_change_of_the_volumes_begins_with_them() {
    let grid = room_grid();
    let volumes = two_volumes();
    let probes = grid.probes() + volumes.probes();
    let mut schedule = Schedule::default();
    schedule.begin_anew(probes, true);
    schedule.next_frame(&grid, &volumes);
    schedule.begin_anew(probes, false);
    assert_ne!(schedule.next_frame(&grid, &volumes).scene_first, 0);
    schedule.begin_anew(probes, true);
    let changed = schedule.next_frame(&grid, &volumes);
    assert_eq!((changed.scene_first, changed.first_probe), (0, 0));
    for _ in 0..3 * probes.div_ceil(PROBES_PER_FRAME) {
        assert_eq!(
            schedule.next_frame(&grid, &volumes).scene_epoch,
            changed.scene_epoch
        );
    }
    schedule.begin_anew(probes, false);
    let next = schedule.next_frame(&grid, &volumes);
    assert_eq!(next.first_probe, schedule.scene_first);
    assert_ne!(next.scene_epoch, changed.scene_epoch);
}

// ADR-0140, part 1: once each probe was measured after the last arrival, the scene begins
// anew once more from the first probe, and only once.
#[test]
fn the_last_beginning_anew_starts_from_the_first_probe() {
    let grid = room_grid();
    let probes = grid.probes();
    let none = VolumeLayout::default();
    let mut schedule = Schedule::default();
    schedule.begin_anew(probes, false);
    schedule.next_frame(&grid, &none);
    schedule.begin_anew(probes, false);
    let arrival = schedule.next_frame(&grid, &none);
    assert_ne!(arrival.scene_first, 0);
    let round = probes.div_ceil(PROBES_PER_FRAME);
    let frames: Vec<_> = (1..=3 * round)
        .map(|_| schedule.next_frame(&grid, &none))
        .collect();
    let anew: Vec<_> = (1..=3 * round)
        .filter(|k| frames[*k as usize - 1].scene_epoch != arrival.scene_epoch)
        .collect();
    // Counted from the frame of the arrival, which is frame 0.
    assert_eq!(anew.first(), Some(&round));
    let again = &frames[round as usize - 1];
    assert_eq!(
        (again.scene_first, again.first_probe, again.measured),
        (0, 0, 0)
    );
    assert!(frames[round as usize..]
        .iter()
        .all(|frame| frame.scene_epoch == again.scene_epoch));
}

#[test]
fn a_beginning_from_the_first_probe_or_after_a_change_of_the_volumes_is_not_repeated() {
    let grid = room_grid();
    let probes = grid.probes();
    let mut schedule = Schedule::default();
    schedule.begin_anew(probes, false);
    let first = schedule.next_frame(&grid, &VolumeLayout::default());
    schedule.next = 5;
    schedule.begin_anew(probes, true);
    let with_volumes = schedule.next_frame(&grid, &VolumeLayout::default());
    for _ in 0..3 * probes.div_ceil(PROBES_PER_FRAME) {
        let frame = schedule.next_frame(&grid, &VolumeLayout::default());
        assert_eq!(frame.scene_epoch, with_volumes.scene_epoch);
    }
    assert_eq!((first.scene_first, with_volumes.scene_first), (0, 0));
}

#[test]
fn with_fewer_probes_the_next_in_turn_exists() {
    let grid = room_grid();
    let mut schedule = Schedule::default();
    schedule.begin_anew(grid.probes(), false);
    for _ in 0..2 {
        schedule.next_frame(&grid, &VolumeLayout::default());
    }
    assert!(schedule.next >= 100);
    schedule.begin_anew(100, false);
    assert!(schedule.next < 100);
    assert_eq!(schedule.scene_first, schedule.next);
}

#[test]
fn the_uniform_has_the_layout_of_the_shader() {
    assert_eq!(std::mem::size_of::<ProbeGridUniform>(), 64);
    assert_eq!(std::mem::offset_of!(ProbeGridUniform, scene_epoch), 28);
    assert_eq!(std::mem::offset_of!(ProbeGridUniform, epoch), 44);
    assert_eq!(std::mem::offset_of!(ProbeGridUniform, measured), 48);
}

#[test]
fn a_huge_scene_has_a_grid_that_follows_the_camera() {
    for size in [
        Vec3::new(10_000.0, 330.0, 10_000.0),
        Vec3::splat(3_300.0),
        Vec3::splat(1e9),
    ] {
        let grid = ProbeGrid::for_scene(-size * 0.5, size * 0.5, ViewLine::at(Vec3::ZERO));
        assert!(grid.follows(), "{size}: {grid:?}");
        assert!(grid.count.element_product() <= MAX_PROBES as i32);
    }
}

// ADR-0140: only a beginning anew starts a transition. A change of the light, or a move of a
// grid that follows the view, keeps the epoch of the scene, by which the pass tells.
#[test]
fn only_a_beginning_anew_changes_the_epoch_of_the_scene() {
    let far = Vec3::splat(1000.0);
    let mut grid = ProbeGrid::for_scene(-far, far, ViewLine::at(Vec3::ZERO));
    let none = VolumeLayout::default();
    let mut schedule = Schedule::default();
    schedule.begin_anew(grid.probes(), false);
    let first = schedule.next_frame(&grid, &none).scene_epoch;
    schedule.restart(grid.probes());
    assert_eq!(schedule.next_frame(&grid, &none).scene_epoch, first);
    assert!(grid.follow(ViewLine::at(Vec3::X * 10.0)));
    schedule.resume(grid.probes());
    assert_eq!(schedule.next_frame(&grid, &none).scene_epoch, first);
    schedule.begin_anew(grid.probes(), false);
    assert_ne!(schedule.next_frame(&grid, &none).scene_epoch, first);
}

/// What is left of the light of before, and of the noise of one measurement, in the average of a
/// probe once it rests, where the probes get back `back` of their light from each other. The rays
/// read what was measured last if `last`, and the average otherwise.
fn left_at_rest(back: f32, last: bool) -> (f32, f32) {
    // `SAMPLES_AFTER_CHANGE` and `new_light_part` in the shaders.
    let (mut samples, mut read) = (4.0_f32, 1.0_f32);
    let (mut average, mut variance) = (1.0_f32, 0.0_f32);
    for _ in 0..ROUNDS {
        let measured = back * read;
        let part = 4.0 / (samples + 8.0);
        average += part * (measured - average);
        variance = (1.0 - part) * (1.0 - part) * variance + part * part;
        read = if last { measured } else { average };
        samples += 1.0;
    }
    (average, variance.sqrt())
}

// Issue #1322: probes that read each other's average keep old light for good.
#[test]
fn old_light_leaves_the_probes_and_the_noise_stays_low() {
    let (kept, _) = left_at_rest(0.8, false);
    let (left, noise) = left_at_rest(0.8, true);
    println!("read the average: {kept}, read the last: {left}, noise {noise}");
    assert!(kept > 0.05 && left < 1e-3 && noise < 0.13);
}
