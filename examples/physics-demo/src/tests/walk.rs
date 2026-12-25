//! Criterion 3: the walk from gravel to wood and back, and what each ground sounds like.

use vibe_engine::physics::{Collider, ColliderShape};
use vibe_engine::prelude::*;

use super::{between, silent, Demo, WoodFile, SECOND};
use crate::scene::{GRAVEL, PATH_Z, PLATFORM_HALF, WALK_END, WOOD};
use crate::walk::WALK_SPEED;

/// The place of the character.
fn at(demo: &mut Demo) -> Vec3 {
    let walker = demo.walker();
    let place = demo.app.world().get::<Transform>(walker).expect("a place");
    place.position
}

/// A fresh demo with the drops cleared and the character standing on its ground.
fn cleared() -> Demo {
    let mut demo = Demo::start(WoodFile::Shipped);
    demo.tap(KeyCode::R);
    demo.run(SECOND / 2);
    demo
}

/// Holds `key` until the character stops at the end, then holds it one second more.
fn cross(demo: &mut Demo, key: KeyCode, end: f32) {
    demo.key(key, true);
    walk_to(demo, end, 10);
    // It walks on until it is past the end. From where `walk_to` saw it that is at most
    // 0.05 m and the way of one frame more, which a tenth of a second covers.
    demo.run(SECOND / 10);
    let stopped = at(demo);
    assert!((stopped.x - end).abs() < 0.05, "it stops at the end");
    demo.run(SECOND);
    assert_eq!(at(demo).x, stopped.x, "it stays at the end");
    demo.key(key, false);
}

/// Runs until the character is at `x`, at most `seconds`.
fn walk_to(demo: &mut Demo, x: f32, seconds: usize) {
    let walker = demo.walker();
    demo.run_until(seconds * SECOND, |demo| {
        let place = demo.app.world().get::<Transform>(walker).expect("a place");
        (place.position.x - x).abs() < 0.05
    });
}

/// The steps from frame `from`, on each half: (gravel, wood).
fn steps_since(demo: &Demo, from: usize) -> (usize, usize) {
    let path = demo.path();
    let steps = demo
        .heard()
        .steps
        .iter()
        .filter(|(frame, _, _)| *frame >= from);
    let grounds: Vec<_> = steps.map(|(_, _, ground)| *ground).collect();
    let on = |half| {
        grounds
            .iter()
            .filter(|ground| **ground == Some(half))
            .count()
    };
    (on(path.gravel), on(path.wood))
}

/// Checks that every step from `from` was heard on its own ground.
fn check_step_sounds(demo: &Demo, from: usize) {
    let path = demo.path();
    for (frame, _, ground) in demo.heard().steps.iter().filter(|s| s.0 >= from) {
        let file = if *ground == Some(path.gravel) {
            GRAVEL
        } else {
            WOOD
        };
        let after = (*frame + 1, *frame + SECOND / 4);
        assert!(
            demo.sounded(file, after.0, after.1),
            "a step sounds its ground"
        );
        let samples = between(&demo.samples, *frame, after.1);
        assert!(!silent(samples), "a step is heard");
    }
}

#[test]
fn req_audio_030_walk_path_outside_platform() {
    let mut demo = cleared();
    let path = demo.path();
    for half in [path.gravel, path.wood] {
        let world = demo.app.world();
        let place = world.get::<Transform>(half).expect("a place").position;
        let collider = world.get::<Collider>(half).expect("a collider");
        let ColliderShape::Box { half_extents } = collider.shape else {
            panic!("each half of the path is a box");
        };
        let near = place.z - half_extents.z;
        assert!(
            near > PLATFORM_HALF,
            "the path lies beyond the edge of the platform"
        );
    }
    let start = at(&mut demo);
    assert!((start.x + WALK_END).abs() < 0.05 && (start.z - PATH_Z).abs() < 0.05);
    let walker = demo.walker();
    let state = demo
        .app
        .world()
        .get::<CharacterState>(walker)
        .expect("a state");
    assert_eq!(state.ground, Some(path.gravel), "it starts on gravel");
}

#[test]
fn req_audio_030_walk_both_ways() {
    let mut demo = cleared();
    let from = demo.frames();
    cross(&mut demo, KeyCode::ArrowRight, WALK_END);
    let (gravel, wood) = steps_since(&demo, from);
    assert!(
        gravel >= 4 && wood >= 4,
        "{gravel} steps on gravel, {wood} on wood"
    );
    check_step_sounds(&demo, from);
    let back = demo.frames();
    cross(&mut demo, KeyCode::ArrowLeft, -WALK_END);
    let (gravel, wood) = steps_since(&demo, back);
    assert!(
        gravel >= 4 && wood >= 4,
        "{gravel} steps on gravel, {wood} on wood back"
    );
    check_step_sounds(&demo, back);
    let place = at(&mut demo);
    assert!(
        (place.z - PATH_Z).abs() < 0.05,
        "the character stays on the path"
    );
    demo.run_until(2 * SECOND, |demo| {
        let output = demo.app.world().resource::<AudioOutput>();
        output.steps().next().is_none()
    });
    let still = demo.frames();
    let steps = demo.heard().steps.len();
    demo.run(SECOND);
    assert_eq!(
        demo.heard().steps.len(),
        steps,
        "standing still starts no steps"
    );
    assert!(
        silent(between(&demo.samples, still, demo.frames())),
        "then silence"
    );
}

#[test]
fn req_audio_030_walk_stops() {
    let mut demo = cleared();
    let start = at(&mut demo);
    demo.key(KeyCode::ArrowRight, true);
    demo.run(2 * SECOND);
    let walked = at(&mut demo).x - start.x;
    let expected = WALK_SPEED * 2.0;
    assert!(
        (walked - expected).abs() < 0.2,
        "it walks at 1.4 m/s: {walked} m in 2 s"
    );
    demo.key(KeyCode::ArrowLeft, true);
    let both = at(&mut demo);
    demo.run(SECOND);
    assert!((at(&mut demo).x - both.x).abs() < 0.05, "both keys stop it");
    demo.key(KeyCode::ArrowLeft, false);
    demo.key(KeyCode::ArrowRight, false);
    let released = at(&mut demo);
    let steps = demo.heard().steps.len();
    demo.run(SECOND);
    assert!(
        (at(&mut demo).x - released.x).abs() < 0.05,
        "release stops it"
    );
    assert!(
        demo.heard().steps.len() <= steps + 1,
        "standing still starts no steps"
    );
    demo.key(KeyCode::ArrowLeft, true);
    walk_to(&mut demo, -WALK_END, 5);
    demo.run(SECOND);
    assert!(
        (at(&mut demo).x + WALK_END).abs() < 0.05,
        "it stops at the gravel end"
    );
}
