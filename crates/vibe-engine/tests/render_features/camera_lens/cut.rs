//! A thing near the camera cuts the disc of a lamp behind it.
//!
//! Each place of a disc is the lamp as one point of the lens sees it. From there, a near thing
//! stands beside where the middle of the lens sees it, by its own blur. Places and lengths are in
//! pixels from the middle of the picture.

use super::stage::*;
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::renderer::Smoothing;

const SIZE: (u32, u32) = (1920, 1080);
const FAR: f32 = 20.0;
const NEAR: f32 = 0.6;
const LAMP_AT: f32 = 70.0;
/// The size of a small lamp.
const SMALL: f32 = 4.0;
/// The rows of the disc.
const ROWS: std::ops::Range<usize> = 500..580;

/// What a lamp adds to the picture, with dark things near the camera from one x to another.
fn added(lens: &CameraLens, things: &[[f32; 2]], lamp_size: f32) -> Option<Light> {
    let seen = |lit: bool| {
        let mut scene = dark();
        let near = pixel_at(NEAR, SIZE.1);
        for [left, right] in things {
            let place = Vec3::new((left + right) / 2.0 * near, 0.0, -NEAR);
            let size = Vec3::new((right - left) * near, 1.0, 0.001);
            scene.cube(place, size, glowing(Vec3::ONE, 0.02));
        }
        if lit {
            let far = pixel_at(FAR, SIZE.1);
            scene.sphere(Vec3::new(LAMP_AT * far, 0.0, -FAR), lamp_size * far, lamp());
        }
        let scene = seen_through(scene, lens);
        let mut renderer = open(&scene, &config(Smoothing::None), SIZE)?;
        Some(light_of(&mut renderer, 2))
    };
    let (mut lit, dark) = (seen(true)?, seen(false)?);
    for (light, other) in lit.pixels.iter_mut().zip(&dark.pixels) {
        *light -= other;
    }
    Some(lit)
}

/// The radius of the blur of something at `distance`.
fn radius(lens: &CameraLens, distance: f32) -> f32 {
    expected(lens, distance) * SIZE.1 as f32 / 2.0
}

/// Where a disc is hidden by a thing from one x to another.
fn hidden(lens: &CameraLens, thing: [f32; 2]) -> [f32; 2] {
    let shrink = 1.0 + radius(lens, NEAR) / radius(lens, FAR);
    thing.map(|x| LAMP_AT + (x - LAMP_AT) / shrink)
}

/// The light of a column of the picture.
fn column(light: &Light, x: usize) -> f32 {
    ROWS.map(|y| light.at(x, y)).sum()
}

/// Checks the disc behind `thing` against the whole disc `free`, column by column and in all.
fn check(lens: &CameraLens, thing: [f32; 2], free: &Light) {
    let [left, right] = hidden(lens, thing);
    let cut = added(lens, &[thing], SMALL).expect("a GPU");
    let whole = radius(lens, FAR);
    let name = format!("focus {}, a thing {thing:?}", lens.focus_distance);
    let (mut wanted, mut found) = (0.0, 0.0);
    for x in 980..1080 {
        let at = x as f32 + 0.5 - SIZE.0 as f32 / 2.0;
        let there = (at + 0.5).min(right) - (at - 0.5).max(left);
        wanted += column(free, x) * (1.0 - there.clamp(0.0, 1.0));
        found += column(&cut, x);
        // The edges are as soft as two half pixels and the lamp itself.
        let edge = (at - left).abs().min((at - right).abs()) < 4.0;
        if edge || (at - LAMP_AT).abs() > whole - 2.0 {
            continue;
        }
        let part = column(&cut, x) / column(free, x);
        let seen = if at > left && at < right { 0.0 } else { 1.0 };
        assert!(
            (part - seen).abs() < 0.05,
            "{name}: {part} of the light at {at}, not {seen}"
        );
    }
    let part = found / wanted;
    assert!(
        (part - 1.0).abs() < 0.03,
        "{name}: {part} of the light of the cut disc"
    );
}

// REQ-RND-099, criterion 10
#[test]
fn req_rnd_099_a_near_post_cuts_the_disc_of_a_lamp() {
    for focus in [1.5, 1.8, 3.0] {
        let lens = lens(focus, 1.4);
        let free = require_gpu!(added(&lens, &[], SMALL));
        check(&lens, [-60.0, 65.0], &free);
    }
}

// REQ-RND-099, criterion 10
#[test]
fn req_rnd_099_a_thin_near_pole_leaves_the_disc_on_both_of_its_sides() {
    for focus in [1.5, 1.8] {
        let lens = lens(focus, 1.4);
        let free = require_gpu!(added(&lens, &[], SMALL));
        check(&lens, [47.0, 65.0], &free);
    }
}

// REQ-RND-099, criterion 10
#[test]
fn req_rnd_099_nothing_of_a_large_lamp_stays_in_the_part_that_is_cut() {
    for focus in [1.5, 1.8] {
        let lens = lens(focus, 1.4);
        // The lamp fills most of what is seen beside the post.
        let post = [-60.0, 65.0];
        let light = require_gpu!(added(&lens, &[post], 10.0));
        let end = hidden(&lens, post)[1] - 8.0 + SIZE.0 as f32 / 2.0;
        let most = (980..end as usize)
            .flat_map(|x| ROWS.map(move |y| (x, y)))
            .map(|(x, y)| light.at(x, y))
            .fold(0.0, f32::max);
        assert!(most < 0.001, "focus {focus}: {most} is left");
    }
}

// REQ-RND-099, criterion 10
#[test]
fn req_rnd_099_a_near_thing_away_from_a_disc_does_not_change_it() {
    let lens = lens(1.5, 1.4);
    let free = require_gpu!(added(&lens, &[], SMALL));
    let beside = added(&lens, &[[-400.0, -300.0]], SMALL).expect("a GPU");
    // The half pixels of the lamp are added in any order, so the last digits differ.
    let apart = free.apart(&beside);
    let peak = free.around(1030, 540, 5);
    assert!(apart < 0.001 * peak, "{apart} apart, of a disc of {peak}");
}
