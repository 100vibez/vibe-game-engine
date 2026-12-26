//! How long bounced light takes to arrive, and what is seen on its way (REQ-RND-105).

use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::SceneBouncedLight;

use crate::common::*;
use crate::even_light::{mean, parts, room, set_lamp, settled, watch, POWER};
use crate::indirect_light;

fn step_of(renderer: &mut HeadlessRenderer, largest_step: f32) {
    renderer.world_mut().insert_resource(SceneBouncedLight {
        largest_step,
        ..Default::default()
    });
}

/// Sets the lamp and returns after how many of `frames` frames 90 % of the change is seen, and
/// the largest step of a part.
fn arrival(renderer: &mut HeadlessRenderer, power: f32, frames: u32) -> (usize, f32) {
    let mut last = parts(&renderer.render(1).expect("a frame should render"));
    let mut means = vec![mean(&last)];
    set_lamp(renderer, power);
    let mut largest = 0.0_f32;
    for _ in 0..frames {
        let (step, _, now) = watch(renderer, last, 1);
        largest = largest.max(step);
        means.push(mean(&now));
        last = now;
    }
    let (from, to) = (means[0], means[frames as usize]);
    let there = |mean: &f32| (mean - from).abs() >= 0.9 * (to - from).abs();
    let after = means.iter().position(there).expect("it arrives");
    (after, largest)
}

// Criterion 12: what a player of a game sees that sets nothing.
#[test]
fn req_rnd_105_by_default_light_arrives_within_two_seconds() {
    let mut renderer = require_gpu!(room(0.0, false));
    settled(&mut renderer);
    let (on, _) = arrival(&mut renderer, POWER, 400);
    let (off, _) = arrival(&mut renderer, 0.0, 400);
    println!("90 % after {on} frames on, {off} off");
    assert!(on <= 120 && off <= 120, "{on} on, {off} off");
}

// Criterion 5. A picture holds whole steps, so the smaller step does not show in the parts; the
// time does.
#[test]
fn req_rnd_105_at_120_frames_a_second_light_takes_twice_the_frames() {
    let mut renderer = require_gpu!(room(0.0, false));
    settled(&mut renderer);
    let (at_60, _) = arrival(&mut renderer, POWER, 400);
    set_lamp(&mut renderer, 0.0);
    settled(&mut renderer);
    renderer.set_frame_seconds(1.0 / 120.0);
    let (at_120, _) = arrival(&mut renderer, POWER, 700);
    println!("90 % after {at_60} frames at 60 a second, {at_120} at 120");
    let times = at_120 as f32 / at_60 as f32;
    assert!((1.7..2.2).contains(&times), "{at_60}, then {at_120}");
}

// Criterion 4, between and beyond the default and 0.
#[test]
fn req_rnd_105_a_larger_step_shows_light_sooner() {
    let mut renderer = require_gpu!(room(0.0, false));
    let mut found = Vec::new();
    for largest_step in [8.0, 255.0, 0.0] {
        set_lamp(&mut renderer, 0.0);
        step_of(&mut renderer, 0.0);
        settled(&mut renderer);
        step_of(&mut renderer, largest_step);
        found.push(arrival(&mut renderer, POWER, 400));
    }
    println!("8, 255 and at once: {found:?}");
    let [eight, all, at_once] = found[..] else {
        panic!("three steps")
    };
    assert!(eight.1 <= 8.0 && at_once.1 > 8.0, "{found:?}");
    assert!(eight.0 < 80 && all.0 <= at_once.0 + 3, "{found:?}");
}

// Criterion 7. The sky lights the probes under the floor and outside of the walls. A probe in the
// room that comes into use must not start from them.
#[test]
fn req_rnd_105_a_new_probe_takes_no_light_through_a_wall() {
    let scene = indirect_light::room_on_a_slab();
    let mut renderer = require_gpu!(indirect_light::renderer(&scene, true, 1.0));
    step_of(&mut renderer, 2.0);
    let along = (-4..=4).map(|along| along as f32);
    let places: Vec<Vec3> = along
        .flat_map(|along| [(4.9, along), (along, 4.9), (along, along)])
        .map(|(x, z)| Vec3::new(x, 0.0, z))
        .collect();
    let mut most = (0.0_f32, 0, Vec3::ZERO);
    for frame in 0..40 {
        let image = renderer.render_hdr(1).expect("a frame should render");
        // Until the first measurement there are no probes, only the sky.
        if renderer.probe_rounds() == Some(0) {
            continue;
        }
        for &place in &places {
            let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
            let seen = x < WIDTH && y < HEIGHT;
            let light = if seen {
                image.get_pixel(x, y).0[1]
            } else {
                0.0
            };
            if light > most.0 {
                most = (light, frame, place);
            }
        }
    }
    println!("closed room: most light {most:?}");
    assert!(most.0 < 0.01, "{most:?}");
}
