//! A lamp that changes leaves the light of everything else alone (REQ-RND-143).

use vibe_engine::render::HeadlessRenderer;

use crate::common::*;
use crate::even_light::{mean, parts, room, set_lamp, settled, POWER};

/// How far 19 of 20 parts of a picture are from those of another at most, as a part of the other.
fn away(now: &[f32], from: &[f32]) -> f32 {
    let mut away: Vec<_> = now
        .iter()
        .zip(from)
        .map(|(now, from)| (now - from).abs() / from.max(1.0))
        .collect();
    away.sort_by(f32::total_cmp);
    away[away.len() * 19 / 20]
}

fn seen_after(renderer: &mut HeadlessRenderer, frames: u32) -> Vec<f32> {
    parts(&renderer.render(frames).expect("frames should render"))
}

// Criterion 1. The light of the change alone is measured, and what is noise in it is a part of the
// change and not of all light.
#[test]
fn req_rnd_143_a_small_change_of_a_lamp_does_not_disturb_the_light() {
    let mut renderer = require_gpu!(room(POWER, false));
    show_bounced_light_at_once(&mut renderer);
    let before = settled(&mut renderer);
    set_lamp(&mut renderer, 0.98 * POWER);
    let most = (0..60).map(|_| away(&seen_after(&mut renderer, 1), &before));
    let most = most.fold(0.0, f32::max);
    println!("small change: at most {most} away");
    assert!(mean(&before) > 50.0, "{}", mean(&before));
    assert!(most < 0.02, "{most}");
}

// Criterion 4, with fewer switches: what goes into the light at rest does not add up.
#[test]
fn req_rnd_143_a_lamp_that_is_switched_often_comes_back_to_its_light() {
    let mut renderer = require_gpu!(room(POWER, false));
    show_bounced_light_at_once(&mut renderer);
    let before = settled(&mut renderer);
    for _ in 0..10 {
        set_lamp(&mut renderer, 0.5 * POWER);
        seen_after(&mut renderer, 12);
        set_lamp(&mut renderer, POWER);
        seen_after(&mut renderer, 12);
    }
    let soon = away(&seen_after(&mut renderer, 30), &before);
    let after = away(&seen_after(&mut renderer, 400), &before);
    println!("switched often: {soon} soon, {after} after");
    assert!(soon < 0.1 && after < 0.02, "{soon} soon, {after} after");
}
