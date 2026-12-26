//! Snow that falls before a camera with a lens (REQ-RND-100).

use super::sprites::square;
use super::stage::*;
use crate::common::*;
use crate::sprites::stage::picture;
use crate::texture_settings::{reader, File};
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Smoothing, Sprite};
use vibe_engine::scene::SceneBuilderExt;

const SIZE: (u32, u32) = (1920, 1080);
const FLAKES: u32 = 60;
/// Frames of 1/60 of a second.
const FRAMES: u32 = 40;

/// Where a flake is in a frame: it falls by a metre in a second and drifts.
fn place(flake: u32, frame: f32) -> Vec3 {
    let part = |by: f32| (flake as f32 * by).fract();
    // Half of them are nearer than the focus.
    let distance = 0.35 + 5.0 * part(0.618_034).powi(3);
    let view = distance * 0.5;
    let drift = (frame * 0.05 + flake as f32).sin() * 0.004 * frame;
    let x = (part(0.754_878) * 2.0 - 1.0) * view + drift;
    let y = (part(0.569_84) * 2.0 - 1.0) * 0.6 * view + (FRAMES as f32 - frame) / 60.0;
    Vec3::new(x, y, -distance)
}

/// How a camera is held in a frame.
type Walk = fn(f32) -> Vec3;

/// The light of the last frame of the fall, and of the same place after it has settled.
fn pictures(walk: Walk, snow: bool) -> Option<[Light; 2]> {
    let mut scene = dark();
    for bar in -12..12 {
        // A wall of pale bars at the focus: something sharp that a veil must not disturb.
        let position = Vec3::new(bar as f32 * 0.09, 0.0, -1.6);
        scene.cube(
            position,
            Vec3::new(0.03, 1.4, 0.01),
            glowing(Vec3::ONE, 0.1),
        );
    }
    if snow {
        for flake in 0..FLAKES {
            let entity = scene.doc.spawn("Flake").position_vec(place(flake, 0.0));
            entity.component("Sprite", &square(0.007, 2.0)).build();
        }
    }
    let scene = seen_through(scene, &lens(1.6, 1.4));
    let mut renderer = open(&scene, &config(Smoothing::Temporal), SIZE)?;
    let step = |renderer: &mut HeadlessRenderer, frame: f32| {
        let world = renderer.world_mut();
        let mut flakes = world.query::<(&Sprite, &mut Transform)>();
        for (flake, (_, mut transform)) in (0..).zip(flakes.iter_mut(world)) {
            transform.position = place(flake, frame);
        }
        renderer.move_camera(walk(frame), Quat::IDENTITY);
    };
    step(&mut renderer, 0.0);
    renderer.run(16).expect("frames are drawn");
    for frame in 1..FRAMES {
        step(&mut renderer, frame as f32);
        renderer.run(1).expect("a frame is drawn");
    }
    step(&mut renderer, FRAMES as f32);
    let moving = light_of(&mut renderer, 1);
    Some([moving, light_of(&mut renderer, 48)])
}

// REQ-RND-100, criterion 4
#[test]
fn req_rnd_100_falling_snow_leaves_no_trail_and_keeps_its_light() {
    let still: Walk = |_| Vec3::ZERO;
    // 1.4 metres in a second, forwards and to the side.
    let walking: Walk = |frame| Vec3::new(0.4, 0.0, -1.3) * (frame / 60.0) * 0.5;
    for (name, walk) in [("still", still), ("walking", walking)] {
        let [moving, settled] = require_gpu!(pictures(walk, true));
        let [bare_moving, bare] = pictures(walk, false).expect("a GPU");
        let (mut behind, mut lost, mut all, mut light) = (0.0, 0.0, 0.0, 0.0);
        for i in 0..settled.pixels.len() {
            let now = moving.pixels[i] - bare_moving.pixels[i];
            let truth = settled.pixels[i] - bare.pixels[i];
            all += truth.abs();
            light += now;
            lost += (truth - now).max(0.0);
            if truth.abs() < 0.001 {
                behind += now.abs();
            }
        }
        let [behind, lost, light] = [behind, lost, light].map(|part: f32| part / all);
        assert!(all > 500.0, "{name}: the snow is seen: {all}");
        assert!(
            behind < 0.03,
            "{name}: {behind} of the light is where no flake is"
        );
        assert!((light - 1.0).abs() < 0.08, "{name}: {light} of the light");
        assert!(lost < 0.07, "{name}: {lost} of the light is missing");
    }
}

/// The light of the last frame in which `sprite` moves over a wall, and of the same frame if it was
/// at its last place all the time. Two frames of a still picture are not the same: each has its own
/// sample place and its own frames before it.
/// `step` is how far it falls in a frame, in pixels.
fn falling(
    (sprite, distance, step): (&Sprite, f32, f32),
    bars: bool,
    files: &[File],
) -> Option<[Light; 2]> {
    let mut scene = dark();
    let pixel = pixel_at(1.6, SIZE.1);
    let wall = Vec3::new(0.0, 0.0, -1.62);
    scene.cube(wall, Vec3::new(3.0, 3.0, 0.01), matte(0.0, 0.0, 0.0));
    // Fine level bars, which a wrong motion downwards smears.
    for bar in (-60..60).filter(|_| bars) {
        let place = Vec3::new(0.0, bar as f32 * 7.0 * pixel, -1.6);
        let size = Vec3::new(500.0 * pixel, 1.5 * pixel, 0.001);
        scene.cube(place, size, glowing(Vec3::ONE, 0.5));
    }
    let scene = seen_through(scene, &lens(1.6, 1.4));
    let place = |frame: f32| {
        let down = (FRAMES as f32 - frame) * step * pixel_at(distance, SIZE.1);
        Transform::from_position(Vec3::new(0.0, down, -distance))
    };
    let last = |moves: bool| {
        let place = |frame: u32| place(if moves { frame } else { FRAMES } as f32);
        let mut renderer = open(&scene, &config(Smoothing::Temporal), SIZE)?;
        renderer.world_mut().insert_resource(reader(files));
        let entity = renderer.world_mut().spawn((sprite.clone(), place(0)));
        renderer.run(16).expect("frames are drawn");
        for frame in 1..FRAMES {
            let world = renderer.world_mut();
            *world.get_mut::<Transform>(entity).expect("a sprite") = place(frame);
            renderer.run(1).expect("a frame is drawn");
        }
        let world = renderer.world_mut();
        *world.get_mut::<Transform>(entity).expect("a sprite") = place(FRAMES);
        Some(light_of(&mut renderer, 1))
    };
    Some([last(true)?, last(false)?])
}

/// The part of the light that is in the wrong place.
fn wrong([moving, still]: &[Light; 2]) -> f32 {
    let pairs = moving.pixels.iter().zip(&still.pixels);
    pairs.map(|(a, b)| (a - b).abs()).sum::<f32>() / still.sum()
}

// REQ-RND-100, criterion 4
#[test]
fn req_rnd_100_a_thin_veil_leaves_the_motion_of_what_is_behind_it() {
    let radius = expected_of_sprite(&lens(1.6, 1.4), 0.5) * SIZE.1 as f32 / 2.0;
    // Flakes before the focus that cover a small part of what is behind them.
    for cover in [0.05f32, 0.15] {
        let side = radius * (cover * std::f32::consts::PI).sqrt() * pixel_at(0.5, SIZE.1);
        let mut veil = square(side, 0.0);
        veil.color = [0.0, 0.0, 0.0, 1.0].into();
        let pictures = require_gpu!(falling((&veil, 0.5, 5.0), true, &[]));
        let wrong = wrong(&pictures);
        assert!(
            wrong < 0.005,
            "{cover} covered: {wrong} of the light of the bars moved"
        );
    }
}

// REQ-RND-100, criterion 4
#[test]
fn req_rnd_100_a_sprite_that_covers_has_its_own_motion() {
    // Thin lines: nothing but the sprite itself can tell how they move.
    let lines = picture(33, 33, |x, y| {
        let is_line = x % 8 == 0 || y % 8 == 0;
        [255, 255, 255, if is_line { 255 } else { 0 }]
    });
    // At the focus, and before it.
    for distance in [1.6, 1.5, 1.4, 1.2] {
        let mut sprite = square(99.0 * pixel_at(distance, SIZE.1), 1.0);
        sprite.picture = Some("lines.png".to_owned());
        sprite.pixels_per_unit *= 33.0;
        let files = [("lines.png", lines.clone())];
        let pictures = require_gpu!(falling((&sprite, distance, 3.3), false, &files));
        let wrong = wrong(&pictures);
        assert!(wrong < 0.06, "{distance} m: {wrong} of the light is wrong");
    }
}
