//! Tests of the choice of the patches.

use super::*;
use crate::light::PointLight;

fn view(turn: f32) -> AirView {
    AirView {
        view: Mat4::from_rotation_y(turn),
        projection: glam::camera::rh::proj::directx::perspective(1.0, 16.0 / 9.0, 0.05, 500.0),
        place: Vec3::ZERO,
    }
}

fn lamp(place: Vec3, light: f32) -> LampUniform {
    LampUniform::from_point(&PointLight::new(Vec3::splat(light), 20.0), place)
}

/// The share of the light near each lamp that its patch has, 0 without a patch.
fn shares(view: &AirView, lamps: &[LampUniform]) -> Vec<f32> {
    let mut shares = vec![0.0; lamps.len()];
    for patch in choose(view, lamps) {
        shares[patch.reach[3] as usize] = patch.reach[2];
    }
    shares
}

#[test]
fn req_rnd_094_a_patch_covers_the_same_part_of_the_picture_at_every_distance() {
    let sizes = [3.0, 12.0, 50.0].map(|distance| {
        let lamps = [lamp(Vec3::new(0.0, 0.0, -distance), 1.0)];
        let patch = choose(&view(0.0), &lamps)[0];
        let [left, low, right, high] = patch.place;
        // The lamp is in the middle of its patch.
        assert!((left + right - 1.0).abs() < 1e-5 && (low + high - 1.0).abs() < 1e-5);
        right - left
    });
    for size in sizes {
        assert!((size - sizes[0]).abs() < 1e-5, "{sizes:?}");
    }
}

#[test]
fn req_rnd_094_a_lamp_beside_or_behind_the_camera_has_no_patch() {
    for place in [
        Vec3::new(0.0, 0.0, 5.0),
        Vec3::new(9.0, 0.0, -1.0),
        Vec3::new(1.0, 0.0, 9.0),
    ] {
        assert!(
            choose(&view(0.0), &[lamp(place, 1.0)]).is_empty(),
            "{place}"
        );
    }
}

#[test]
fn req_rnd_094_the_brightest_lamps_get_the_patches() {
    let lamps: Vec<_> = (0..40)
        .map(|i| {
            let across = i as f32 * 0.3 - 6.0;
            // Every second lamp is ten times as bright.
            let light = if i % 2 == 0 { 10.0 } else { 1.0 };
            lamp(Vec3::new(across, 0.0, -20.0), light)
        })
        .collect();
    let chosen = choose(&view(0.0), &lamps);
    assert!(chosen.len() <= MAX_PATCHES);
    assert!(chosen
        .iter()
        .all(|patch| (patch.reach[3] as usize).is_multiple_of(2)));
}

#[test]
fn req_rnd_094_a_patch_comes_and_goes_without_a_jump() {
    // 24 lamps around the camera at many distances: which 16 are the brightest changes as it
    // turns.
    let lamps: Vec<_> = (0..24)
        .map(|i| {
            let angle = i as f32 * 0.09;
            let distance = 4.0 + (i * 7 % 11) as f32;
            lamp(Vec3::new(angle.sin(), 0.0, -angle.cos()) * distance, 1.0)
        })
        .collect();
    let mut before = shares(&view(0.0), &lamps);
    let mut changed = false;
    for step in 1..4000 {
        let turned = view(step as f32 * 0.0005);
        let now = shares(&turned, &lamps);
        for (number, (before, now)) in before.iter().zip(&now).enumerate() {
            let patch = patch(&turned, number, &lamps[number]);
            // At the edge of the picture a patch has no part in it yet.
            if patch.is_some_and(|(_, patch)| patch.place[0] < 0.95 && patch.place[2] > 0.05) {
                assert!((before - now).abs() < 0.1, "{number}: {before} to {now}");
                changed |= before != now;
            }
        }
        before = now;
    }
    assert!(changed, "no share changed, so the test shows nothing");
}

#[test]
fn req_rnd_094_every_lamp_finds_its_own_patch() {
    let lamps: Vec<_> = (0..12)
        .map(|i| lamp(Vec3::new(i as f32 - 6.0, 0.0, -12.0), 1.0 + i as f32))
        .collect();
    let made = LitAirUniform::new([64, 32, 32], &view(0.0), &lamps);
    for number in 0..lamps.len() {
        let word = made.patch_of_lamp[number / 16][(number / 4) % 4];
        let patch = (word >> (8 * (number % 4))) & 255;
        assert!(patch > 0, "lamp {number}");
        assert_eq!(made.patches[patch as usize - 1].reach[3] as usize, number);
    }
}
