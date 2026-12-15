//! A fixed view holds the eye of the player where it is put, whatever the mouse does
//! (REQ-DEMO-001), so that a picture of the game is the same each time.

mod common;

use common::Run;
use vibe_demo::{game, project_folder, FixedView};
use vibe_engine::assets::project::Project;
use vibe_engine::core::{Clock, FixedTime, WindowReport};
use vibe_engine::prelude::*;

/// The demo on its project with a fixed view, after its first frames.
fn start_with(view: FixedView) -> Run {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let mut app = game(project).resource(view).into_app();
    let step = app.world().resource::<FixedTime>().step();
    app.insert_resource(Clock::with_frames_of(step));
    let mut run = Run { app };
    run.frames(2);
    run
}

/// Where the eye is in the world, and the direction in which it looks.
fn eye(run: &mut Run) -> (Vec3, Vec3) {
    let player = run.position("Player");
    let camera = run.entity("Camera");
    let view = run.app.world().get::<Transform>(camera).expect("a view");
    (player + view.position, view.rotation * Vec3::NEG_Z)
}

#[test]
fn req_demo_001_the_fixed_view_holds_the_eye_whatever_the_mouse_does() {
    let view = FixedView {
        eye: Vec3::new(6.5, 2.2, 4.5),
        target: Vec3::new(-2.0, 0.6, -12.0),
    };
    let mut run = start_with(view);
    let towards = (view.target - view.eye).normalize();

    for _ in 0..30 {
        run.frame(&[WindowReport::RawMotion { x: 40.0, y: -25.0 }]);
    }

    let (at, ahead) = eye(&mut run);
    assert!(at.distance(view.eye) < 1e-4, "the eye is at {at}");
    assert!(
        ahead.distance(towards) < 1e-4,
        "the eye looks along {ahead}"
    );
}

#[test]
fn req_demo_001_without_a_fixed_view_the_mouse_turns_the_eye() {
    let mut run = Run::start();
    let (_, before) = eye(&mut run);

    run.frame(&[WindowReport::RawMotion { x: 40.0, y: 0.0 }]);

    let (_, after) = eye(&mut run);
    assert!(before.distance(after) > 1e-3, "{before} {after}");
}
