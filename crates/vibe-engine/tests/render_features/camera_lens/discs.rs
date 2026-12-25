//! The size and the light of the discs of lamps.

use super::stage::*;
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::renderer::Smoothing;

const FAR: f32 = 30.0;

/// A lamp of about `pixels` pixels of a picture of 1080 lines, 30 metres away.
fn small_lamp(scene: &mut TestScene, x: f32, pixels: f32) {
    let size = pixels * pixel_at(FAR, 1080);
    scene.sphere(Vec3::new(x, 0.0, -FAR), size, lamp());
}

// REQ-RND-099, criteria 2 and 3
#[test]
fn req_rnd_099_a_lamp_is_a_disc_of_the_size_of_the_formula_at_1080_and_at_1440() {
    for lens in [lens(1.5, 1.4), lens(1.5, 2.8)] {
        let mut scene = dark();
        small_lamp(&mut scene, 0.0, 3.0);
        let scene = seen_through(scene, &lens);
        let parts = [(1920, 1080), (2560, 1440)].map(|size| {
            let mut renderer = open(&scene, &config(Smoothing::None), size)?;
            let light = light_of(&mut renderer, 2);
            let peak = light.around(size.0 as usize / 2, size.1 as usize / 2, 5);
            Some((light.diameter(peak / 2.0), size.1 as f32))
        });
        let formula = expected(&lens, FAR);
        for part in parts {
            let (found, height) = require_gpu!(part);
            // The lamp itself is 3 pixels of 1080 wide, which softens the edge and not the middle.
            let off = (found - formula * height).abs();
            let allowed = (0.05 * formula * height).max(1.0);
            assert!(
                off <= allowed,
                "{found} pixels of {height} at f/{}, not {}",
                lens.aperture,
                formula * height
            );
        }
        let [small, large] = parts.map(|part| part.map_or(0.0, |(found, height)| found / height));
        assert!(
            (small / large - 1.0).abs() < 0.04,
            "{small} and {large} of the height"
        );
    }
}

// REQ-RND-099, criterion 4
#[test]
fn req_rnd_099_a_disc_has_the_light_of_its_lamp() {
    for pixels in [1.5, 3.0, 8.0] {
        let mut scene = dark();
        small_lamp(&mut scene, 0.3, pixels);
        let size = (1920, 1080);
        let without = require_gpu!(open(&scene, &config(Smoothing::None), size));
        let sharp = light_of(&mut { without }, 2).sum();
        let scene = seen_through(scene, &lens(1.5, 1.4));
        let mut with = open(&scene, &config(Smoothing::None), size).expect("a GPU");
        let part = light_of(&mut with, 2).sum() / sharp;
        assert!(
            (part - 1.0).abs() < 0.05,
            "a lamp of {pixels} pixels keeps {part}"
        );
    }
}

// REQ-RND-099, criterion 4
#[test]
fn req_rnd_099_two_discs_over_each_other_add_up() {
    let size = (1920, 1080);
    let picture = |lamps: &[f32]| {
        let mut scene = dark();
        for &x in lamps {
            small_lamp(&mut scene, x, 3.0);
        }
        let scene = seen_through(scene, &lens(1.5, 1.4));
        let mut renderer = open(&scene, &config(Smoothing::None), size)?;
        Some(light_of(&mut renderer, 2))
    };
    // Half a disc apart.
    let apart = 0.25 * expected(&lens(1.5, 1.4), FAR) * 1080.0 * pixel_at(FAR, 1080);
    let left = require_gpu!(picture(&[-apart]));
    let right = picture(&[apart]).expect("a GPU");
    let both = picture(&[-apart, apart]).expect("a GPU");
    let middle = |light: &Light| light.around(960, 540, 7);
    let one = middle(&left);
    assert!(one > 0.1, "the disc reaches the middle: {one}");
    let sum = one + middle(&right);
    let found = middle(&both);
    assert!((found / sum - 1.0).abs() < 0.05, "{found}, and not {sum}");
}

/// A wall of `count` lamps in the dark, one half pixel each, with gaps between them.
fn wall(count: u32) -> TestScene {
    let mut scene = dark();
    let step = pixel_at(FAR, 1080) * 4.0;
    // Bars of lamps: each covers many pixels along its length and one across.
    let bars = count.div_ceil(960);
    for bar in 0..bars {
        let y = (bar as f32 - bars as f32 / 2.0) * step;
        let size = Vec3::new(1920.0, 2.0, 2.0) * pixel_at(FAR, 1080);
        scene.cube(Vec3::new(0.0, y, -FAR), size, glowing(Vec3::ONE, 40.0));
    }
    scene
}

// REQ-RND-099, criterion 5: 32,768 discs are the most of a frame.
#[test]
fn req_rnd_099_more_bright_pixels_than_discs_give_a_sound_picture_without_a_jump() {
    let size = (1920, 1080);
    let lens = lens(1.5, 1.4);
    // The number of bright half pixels goes from few to twice as many as there are discs.
    let mut before: Option<f32> = None;
    for thousands in [8, 14, 20, 26, 32, 38, 60] {
        let scene = wall(thousands * 1000);
        let mut renderer = require_gpu!(open(&scene, &config(Smoothing::None), size));
        let sharp = light_of(&mut renderer, 2).sum();
        let scene = seen_through(scene, &lens);
        let mut renderer = open(&scene, &config(Smoothing::None), size).expect("a GPU");
        let frames = [3, 1, 1].map(|frames| light_of(&mut renderer, frames));
        for light in &frames {
            assert!(light
                .pixels
                .iter()
                .all(|light| light.is_finite() && *light >= 0.0));
        }
        let part = frames[0].sum() / sharp;
        // The discs at the left and the right are cut by the edge.
        assert!(
            (0.9..1.05).contains(&part),
            "{thousands} thousand keep {part}"
        );
        let last = before.replace(part).unwrap_or(part);
        assert!(
            (part / last - 1.0).abs() < 0.03,
            "{thousands} thousand: {part} after {last}"
        );
        // Which pixels become discs does not change from frame to frame.
        let middle = |light: &Light| light.around(960, 540, 41);
        for light in &frames[1..] {
            let apart = (middle(light) / middle(&frames[0]) - 1.0).abs();
            assert!(
                apart < 0.01,
                "{thousands} thousand: frames are {apart} apart"
            );
        }
    }
}

// REQ-RND-099, criterion 5
#[test]
fn req_rnd_099_nothing_jumps_while_the_bright_pixels_grow_past_the_most_discs() {
    let mut scene = wall(57_600);
    let bars = scene.doc.entities.len();
    let pixel = pixel_at(FAR, 1080);
    // One bar apart from the others, which is looked at.
    let place = Vec3::new(0.0, 300.0 * pixel, -FAR);
    let size = Vec3::new(1920.0, 2.0, 2.0) * pixel;
    scene.cube(place, size, glowing(Vec3::ONE, 40.0));
    assert!(bars > 60, "the camera and 60 bars");
    let scene = seen_through(scene, &lens(1.5, 1.4));
    let opened = open(&scene, &config(Smoothing::None), (1920, 1080));
    let mut renderer = require_gpu!(opened);
    // The wall is behind the camera first, and two of its bars come into view in each frame.
    let mut hidden: Vec<Entity> = Vec::new();
    let world = renderer.world_mut();
    let mut bars = world.query::<(Entity, &mut Transform)>();
    for (bar, mut transform) in bars.iter_mut(world) {
        if transform.position.z == -FAR && transform.position.y < 200.0 * pixel {
            transform.position.z = FAR;
            hidden.push(bar);
        }
    }
    let seen = |renderer: &mut _| light_of(renderer, 1).around(960, 240, 41);
    let first = {
        light_of(&mut renderer, 3);
        seen(&mut renderer)
    };
    let mut last = first;
    while !hidden.is_empty() {
        for bar in hidden.split_off(hidden.len().saturating_sub(2)) {
            let world = renderer.world_mut();
            let mut transform = world.get_mut::<Transform>(bar).expect("a bar");
            transform.position.z = -FAR;
        }
        // The discs hand their light over to the gather, which is about 5 % darker here. That
        // takes several frames, also when each brings an eighth of the most discs.
        let now = seen(&mut renderer);
        let left = hidden.len();
        assert!(
            (now / last - 1.0).abs() < 0.025,
            "{left} bars left: {now} after {last}"
        );
        last = now;
    }
    assert!(
        (last / first - 1.0).abs() < 0.06,
        "{last} at the end, {first} at first"
    );
}
