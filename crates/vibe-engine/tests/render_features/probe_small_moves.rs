//! A body that settles by less than 2 cm leaves the light of the probes alone
//! (ADR-0138, amendment of 2026-12-22).

use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{IndirectLight, Mesh, RenderConfig};

use crate::common::*;
use crate::open_sky::reference;
use crate::open_sky_changes::{card, take_away_the_card};

/// More frames than the probes of this scene need to rest.
const AT_MOST: u32 = 1200;
/// Frames after a move: an object counts as still again after 30, and the scene of the rays
/// is then built on another thread.
const AFTER: u32 = 60;
const PLACE: Vec3 = Vec3::new(0.0, 0.5, 0.0);

/// A crate on a floor in the sun, drawn until the probes rest, and the crate.
/// `None` without a GPU.
fn rested_crate() -> Option<(HeadlessRenderer, Entity)> {
    rested_crate_in(TestScene::with_floor(Vec3::new(0.0, 3.0, 6.0), Vec3::ZERO))
}

/// The same in a scene with more things.
fn rested_crate_in(mut scene: TestScene) -> Option<(HeadlessRenderer, Entity)> {
    scene.sun(sun_light());
    let config = RenderConfig {
        indirect_light: IndirectLight::Probes,
        ..RenderConfig::default()
    };
    let mut renderer = scene.renderer(&config)?;
    let body = renderer.world_mut().spawn((
        Transform::from_position(PLACE),
        Mesh::cube(),
        matte(0.8, 0.3, 0.2),
    ));
    renderer.run(2).expect("frames should render");
    let mut frames = 2;
    while !rests(&renderer) {
        assert!(frames < AT_MOST, "the probes do not rest");
        renderer.run(1).expect("a frame should render");
        frames += 1;
    }
    Some((renderer, body))
}

fn rests(renderer: &HeadlessRenderer) -> bool {
    renderer.probes_rest().expect("there are probes")
}

/// Moves the crate to `place` and tells whether the probes rested in every frame after it.
fn rests_after_a_move(renderer: &mut HeadlessRenderer, body: Entity, place: Vec3) -> bool {
    let world = renderer.world_mut();
    world.get_mut::<Transform>(body).expect("a crate").position = place;
    (0..AFTER).fold(true, |rested, _| {
        renderer.run(1).expect("a frame should render");
        rested && rests(renderer)
    })
}

/// A crate that was placed a centimetre above the floor and fell when the physics began made
/// every probe measure anew a second later, and the light of the picture stepped.
#[test]
fn a_crate_that_settles_leaves_the_probes_at_rest() {
    let (mut renderer, body) = require_gpu!(rested_crate());
    let sunk = PLACE - Vec3::Y * 0.01;
    assert!(rests_after_a_move(&mut renderer, body, sunk));
}

/// Small moves add up: what counts is the distance from the place that the rays know.
#[test]
fn a_crate_that_creeps_away_is_measured_anew() {
    let (mut renderer, body) = require_gpu!(rested_crate());
    let step = |count: f32| PLACE + Vec3::X * 0.004 * count;
    let steps = (1..=4).map(|count| step(count as f32));
    for place in steps {
        assert!(rests_after_a_move(&mut renderer, body, place));
    }
    assert!(!rests_after_a_move(&mut renderer, body, step(5.1)));
}

/// The red, green and blue light of all pixels. The alpha of a pixel is no light.
fn picture(renderer: &mut HeadlessRenderer) -> Vec<f32> {
    let picture = renderer.render_hdr(1).expect("a frame should render");
    let light = picture.pixels().flat_map(|pixel| pixel.0[..3].to_vec());
    light.collect()
}

/// The largest difference of two pictures, as a part of the brightest light in them.
fn difference(one: &[f32], other: &[f32]) -> f32 {
    let pairs = || one.iter().zip(other);
    assert!(pairs().all(|(a, b)| a.is_finite() && b.is_finite()));
    let most = pairs().map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    most / reference(pairs().map(|(a, b)| a.max(*b)).fold(0.0, f32::max))
}

/// The largest difference from the picture `before` in the next frames, and in how many of them the
/// probes did not rest.
fn watch(renderer: &mut HeadlessRenderer, before: &[f32]) -> (f32, u32) {
    let frames = (0..AFTER).map(|_| {
        let change = difference(before, &picture(renderer));
        (change, u32::from(!rests(renderer)))
    });
    frames.fold((0.0, 0), |all, one| (all.0.max(one.0), all.1 + one.1))
}

/// The rays of the probes meet all of a card, whatever its mask draws. So a change of the mask
/// alone is none for them (REQ-RND-156, criterion 6).
#[test]
fn a_card_that_is_drawn_no_more_leaves_the_probes_at_rest() {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 3.0, 6.0), Vec3::ZERO);
    // Behind the camera, and its shadow falls beside what the camera sees.
    scene.cube(Vec3::new(0.0, 1.0, 9.0), Vec3::new(2.0, 2.0, 0.02), card());
    let (mut renderer, _) = require_gpu!(rested_crate_in(scene));
    renderer.run(AFTER).expect("frames should render");
    let before = picture(&mut renderer);
    let still = watch(&mut renderer, &before);
    take_away_the_card(&mut renderer);
    let after = watch(&mut renderer, &before);
    println!("largest change and frames without rest: {still:?} before, {after:?} after");
    assert_eq!((still.1, after.1), (0, 0), "the probes measure anew");
    assert!(
        after.0 <= still.0,
        "the picture changes: {after:?}, {still:?}"
    );
}
