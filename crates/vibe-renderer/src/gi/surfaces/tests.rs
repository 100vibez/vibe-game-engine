use std::collections::BTreeSet;

use super::*;

const EYE: Vec3 = Vec3::new(0.3, 1.7, 0.2);

/// Where the rays of a look around, in all directions from `eye`, find the floor at the height 0,
/// up to 200 m away.
fn floor(eye: Vec3, look: u32) -> Vec<(Vec3, Vec3)> {
    let rays = 60_000;
    let hit = |i: u32| {
        let down = (i as f32 + (0.5 + look as f32 * 0.618_034).fract()) / rays as f32 + 1e-9;
        let (sin, cos) = (i as f32 * 2.399_963 + look as f32).sin_cos();
        let flat = (1.0 - down * down).sqrt();
        eye + Vec3::new(cos * flat, -down, sin * flat) * (eye.y / down)
    };
    let hits = (0..rays).map(hit);
    hits.filter(|hit| hit.distance(eye) < 200.0)
        .map(|hit| (hit, Vec3::Y))
        .collect()
}

/// So many looks around from a place. Returns the probes that are new.
fn look(probes: &mut SurfaceProbes, eye: Vec3, looks: std::ops::Range<u32>) -> Vec<(u32, Place)> {
    let mut new = Vec::new();
    for number in looks {
        probes.see(eye, floor(eye, number));
        new.extend(probes.end_look(eye));
    }
    new
}

#[test]
fn a_surface_in_sight_has_the_eight_probes_of_its_cell() {
    let mut probes = SurfaceProbes::new(8192);
    look(&mut probes, EYE, 0..16);
    let table = probes.table(16384);
    for distance in [0.5_f32, 5.0, 16.0, 17.0, 40.0, 120.0] {
        let place = Vec3::new(EYE.x + distance, 0.0, EYE.z);
        let level = levels_at(EYE.distance(place)).0;
        let away = (EYE - place).normalize() * READ_FROM.0 + Vec3::Y * READ_FROM.1;
        let cell = Place::around(place + away * spacing(level), level);
        let rows = (0..16384).map(|step| table[(row_of(cell, 16384) + step) as usize % 16384]);
        let mut rows = rows.take_while(|row| row.level != EMPTY);
        let found = rows.any(|row| (row.at, row.level) == (cell.at, cell.level));
        assert!(found, "no probes {distance} m away");
    }
}

#[test]
fn cells_share_their_probes_and_no_two_probes_share_a_place() {
    let mut probes = SurfaceProbes::new(8192);
    let new = look(&mut probes, EYE, 0..1);
    assert_eq!(new.len() as u32, probes.count());
    let places: BTreeSet<_> = new.iter().map(|(index, _)| index).collect();
    assert_eq!(places.len(), new.len());
    let cells = probes.cells.values().filter(|seen| seen.placed).count();
    assert!(new.len() < 4 * cells, "{} for {cells} cells", new.len());
}

#[test]
fn a_camera_that_stays_or_makes_a_step_changes_few_probes() {
    let mut probes = SurfaceProbes::new(8192);
    look(&mut probes, EYE, 0..40);
    let kept = probes.probes.clone();
    let part = |new: Vec<_>| new.len() as f32 / kept.len() as f32;
    let still = part(look(&mut probes, EYE, 40..41));
    let step = part(look(&mut probes, EYE + Vec3::X * 0.05, 41..42));
    println!("new: {still} at rest, {step} in a step, of {}", kept.len());
    assert!(
        still < 0.01 && step < 0.02,
        "new: {still} at rest, {step} in a step"
    );
    let stays = |(place, used): &(&Place, &Used)| {
        (probes.probes.get(place)).is_some_and(|now| now.index == used.index)
    };
    let stayed = kept.iter().filter(stays).count();
    assert!(stayed * 50 > kept.len() * 49, "{stayed} of {}", kept.len());
}

#[test]
fn a_long_walk_never_needs_more_probes_than_there_are() {
    for most in [300, 2048] {
        let mut probes = SurfaceProbes::new(most);
        for step in 0..60 {
            look(
                &mut probes,
                EYE + Vec3::X * 2.0 * step as f32,
                step..step + 1,
            );
            assert!(probes.count() <= most);
            assert_eq!(probes.count() + probes.free.len() as u32, most);
        }
        let eye = EYE + Vec3::X * 118.0;
        let below = Place::around(Vec3::new(eye.x, 0.225, eye.z), 0);
        let placed = probes.cells.get(&below).is_some_and(|seen| seen.placed);
        assert!(placed, "{most}: none below the camera");
    }
}
