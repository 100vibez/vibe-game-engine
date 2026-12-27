use std::collections::BTreeSet;

use super::gather::READ_FROM;
use super::place::levels_at;
use super::*;

mod gpu_tests;

const EYE: Vec3 = Vec3::new(0.3, 1.7, 0.2);

/// Where the rays of a look around, in all directions from `eye`, find the floor at the height 0,
/// up to 110 m away, for which there are probes enough.
fn floor(eye: Vec3, look: u32) -> Vec<Surface> {
    let rays = 60_000;
    let hit = |i: u32| {
        let down = (i as f32 + (0.5 + look as f32 * 0.618_034).fract()) / rays as f32 + 1e-9;
        let (sin, cos) = (i as f32 * 2.399_963 + look as f32).sin_cos();
        let flat = (1.0 - down * down).sqrt();
        eye + Vec3::new(cos * flat, -down, sin * flat) * (eye.y / down)
    };
    let hits = (0..rays).map(hit);
    hits.filter(|hit| hit.distance(eye) < 110.0)
        .map(|place| Surface {
            place,
            normal: Vec3::Y,
            width: f32::MAX,
            sight: (0, 0),
        })
        .collect()
}

/// So many looks around from a place, with the probes measured once and a cell coming fully from
/// one to the next. Returns how many probes are new.
fn look(probes: &mut SurfaceProbes, eye: Vec3, looks: std::ops::Range<u32>) -> u32 {
    let new = looks.map(|number| {
        probes.see(eye, floor(eye, number));
        probes.end_look(eye, moment(number))
    });
    new.sum()
}

fn moment(look: u32) -> Moment {
    Moment {
        clock: look * fade::WHOLE_SHARE,
        rounds: look as f32,
    }
}

/// Whether the cell that the picture reads at a place of the floor is in the table.
fn is_read(probes: &SurfaceProbes, place: Vec3) -> bool {
    let level = levels_at(EYE.distance(place)).0;
    let away = (EYE - place).normalize() * READ_FROM.0 + Vec3::Y * READ_FROM.1;
    let cell = Place::around(place + away * spacing(level), level);
    let named = |row: &tables::Row| row.at == cell.at && row.state & 15 == level;
    let rows = probes.rows();
    let first = tables::row_of(cell) as usize;
    let mut rows = rows.iter().cycle().skip(first);
    rows.by_ref()
        .take_while(|row| row.state != u32::MAX)
        .any(named)
}

#[test]
fn a_surface_in_sight_has_the_eight_probes_of_its_cell() {
    let mut probes = SurfaceProbes::new(0);
    look(&mut probes, EYE, 0..16);
    for distance in [0.5_f32, 5.0, 16.0, 17.0, 40.0, 100.0] {
        let place = Vec3::new(EYE.x + distance, 0.0, EYE.z);
        assert!(is_read(&probes, place), "no probes {distance} m away");
    }
}

/// A strip of the floor, 45 m long, under a roof 4 m above it.
fn under_roof(eye: Vec3, look: u32) -> Vec<Surface> {
    let mut found = floor(eye, look);
    found.retain(|surface| surface.place.x < 45.0 && surface.place.z.abs() < 3.0);
    for surface in &mut found {
        surface.width = 4.0;
    }
    found
}

#[test]
fn under_a_roof_narrow_cells_are_where_wide_ones_lead() {
    let mut probes = SurfaceProbes::new(0);
    for number in 0..60 {
        probes.see(EYE, under_roof(EYE, number));
        probes.end_look(EYE, moment(number));
    }
    let place = Vec3::new(EYE.x + 40.0, 0.0, EYE.z);
    assert_eq!(levels_at(EYE.distance(place)).0, 2);
    let away = (EYE - place).normalize() * READ_FROM.0 + Vec3::Y * READ_FROM.1;
    let seen = [0, 1, 2].map(|level| {
        let cell = Place::around(place + away * spacing(level), level);
        let seen = probes.cells.get(&cell).expect("a cell");
        (seen.role.leads_on, seen.placed.is_some())
    });
    assert_eq!(seen, [(false, true), (true, false), (true, true)]);
}

#[test]
fn wide_cells_get_their_probes_before_narrow_ones() {
    let enough = {
        let mut probes = SurfaceProbes::new(0);
        look(&mut probes, EYE, 0..20);
        probes.count()
    };
    let mut probes = SurfaceProbes::new(SURFACE_PROBES - enough);
    for number in 0..60 {
        probes.see(EYE, under_roof(EYE, number));
        probes.end_look(EYE, moment(number));
    }
    let wide = (probes.cells.values()).filter(|seen| seen.role.by_distance);
    let (all, without) = wide.fold((0, 0), |(all, without), seen| {
        (all + 1, without + u32::from(seen.placed.is_none()))
    });
    assert!(
        without * 50 < all,
        "{without} of {all} wide cells have no probes"
    );
}

#[test]
fn a_cell_counts_only_after_its_probes_were_measured() {
    let mut probes = SurfaceProbes::new(0);
    let place = EYE - Vec3::Y * EYE.y;
    look(&mut probes, EYE, 0..6);
    assert!(probes.changes() && !is_read(&probes, place));
    look(&mut probes, EYE, 6..7);
    assert!(is_read(&probes, place));
}

#[test]
fn cells_share_their_probes_and_no_two_probes_share_a_place() {
    let mut probes = SurfaceProbes::new(0);
    let new = look(&mut probes, EYE, 0..1);
    assert_eq!(new, probes.count());
    let slots: BTreeSet<_> = probes.probes.values().map(|probe| probe.slot).collect();
    assert_eq!(slots.len() as u32, new);
    let cells = probes.placed as u32;
    assert!(new < 4 * cells, "{new} for {cells} cells");
}

#[test]
fn a_camera_that_stays_or_makes_a_step_changes_few_probes() {
    let mut probes = SurfaceProbes::new(0);
    look(&mut probes, EYE, 0..40);
    let kept = probes.probes.clone();
    let part = |new: u32| new as f32 / kept.len() as f32;
    let still = part(look(&mut probes, EYE, 40..41));
    let step = part(look(&mut probes, EYE + Vec3::X * 0.05, 41..42));
    println!("new: {still} at rest, {step} in a step, of {}", kept.len());
    assert!(
        still < 0.01 && step < 0.02,
        "new: {still} at rest, {step} in a step"
    );
    let stays = |(place, used): &(&Place, &Used)| {
        (probes.probes.get(place)).is_some_and(|now| now.slot == used.slot)
    };
    let stayed = kept.iter().filter(stays).count();
    assert!(stayed * 50 > kept.len() * 49, "{stayed} of {}", kept.len());
}

/// Walks 118 m over the floor with `most` probes: there are never more, none is lost, and there
/// are some below the camera at the end. One test for each number: together they took 22 to 26 s
/// of the 30 that a test may take in the checks of a pull request.
fn walk_far_with(most: u32) {
    let mut probes = SurfaceProbes::new(SURFACE_PROBES - most);
    for step in 0..60 {
        let eye = EYE + Vec3::X * 2.0 * step as f32;
        look(&mut probes, eye, 4 * step..4 * step + 4);
        assert!(probes.count() <= most);
        assert_eq!(probes.count() + probes.free.len() as u32, most);
    }
    let eye = EYE + Vec3::X * 118.0;
    let below = Place::around(Vec3::new(eye.x, 0.225, eye.z), 0);
    let placed = |seen: &Seen| seen.placed.is_some_and(|placed| !placed.goes());
    assert!(
        probes.cells.get(&below).is_some_and(placed),
        "{most}: none below the camera"
    );
}

#[test]
fn a_long_walk_never_needs_more_probes_than_there_are() {
    walk_far_with(2048);
}

#[test]
fn a_long_walk_never_needs_more_probes_than_there_are_when_they_are_few() {
    walk_far_with(600);
}

#[test]
fn a_camera_that_stays_comes_to_rest_with_too_few_probes() {
    let mut probes = SurfaceProbes::new(SURFACE_PROBES - 600);
    look(&mut probes, EYE, 0..60);
    let settled = (60..100).find(|number| {
        probes.settle(EYE, moment(*number));
        !probes.changes()
    });
    assert!(settled.is_some(), "cells still come and go");
    assert_eq!(probes.settle(EYE, moment(100)), 0);
}

#[test]
fn volumes_take_their_places_from_the_surfaces() {
    let mut probes = SurfaceProbes::new(0);
    look(&mut probes, EYE, 0..10);
    let count = probes.count();
    probes.start_from(4096);
    assert!(probes.count() < count);
    assert!(probes.probes.values().all(|probe| probe.slot >= 4096));
    let left = SURFACE_PROBES - 4096;
    assert_eq!(probes.count() + probes.free.len() as u32, left);
}

#[test]
fn a_corner_that_no_surface_of_the_cell_sees_does_not_count() {
    let mut probes = SurfaceProbes::new(0);
    let place = EYE - Vec3::Y * EYE.y;
    let below = |sight: u8| Surface {
        place,
        normal: Vec3::Y,
        width: f32::MAX,
        sight: (0, sight),
    };
    let hidden = |probes: &SurfaceProbes| {
        let rows = probes.rows();
        let row = rows.iter().find(|row| row.state != u32::MAX);
        row.map(|row| row.probes.map(|probe| probe >> 15))
    };
    // Two places see one corner each.
    for number in 0..8 {
        probes.see(EYE, [below(0b1), below(0b1000)]);
        probes.end_look(EYE, moment(number));
    }
    assert_eq!(hidden(&probes), Some([0, 1, 1, 0, 1, 1, 1, 1]));
    // What is seen later does not change the light at once.
    probes.see(EYE, [below(0b10)]);
    probes.end_look(EYE, moment(8));
    assert_eq!(hidden(&probes), Some([0, 1, 1, 0, 1, 1, 1, 1]));
    // A wall came before the first corner: the cell goes, and comes again with what is seen now.
    probes.look_anew();
    for number in 9..60 {
        probes.see(EYE, [below(0b1000), below(0b10)]);
        probes.end_look(EYE, moment(number));
    }
    assert_eq!(hidden(&probes), Some([1, 0, 1, 0, 1, 1, 1, 1]));
}
