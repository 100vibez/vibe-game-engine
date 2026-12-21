//! A fixed view holds the eye of the player where it is put, whatever the mouse does
//! (REQ-DEMO-001), so that a picture of the game is the same each time.

mod common;

use std::time::Duration;

use common::Run;
use vibe_demo::change::FIRST_LEVEL;
use vibe_demo::{game_at, project_folder, Destination, FixedView};
use vibe_engine::assets::project::Project;
use vibe_engine::core::{Clock, FixedTime, StepPoses, WindowReport};
use vibe_engine::prelude::*;

/// The view of the tests: from the start of the player in the courtyard, over the
/// courtyard.
const VIEW: FixedView = FixedView {
    eye: Vec3::new(6.5, 2.2, 4.5),
    target: Vec3::new(-2.0, 0.6, -12.0),
};

/// The frame at which the pictures of a review are taken.
const PICTURE_FRAME: u64 = 300;

/// The demo started directly in the Courtyard with a fixed view, after its first frames.
fn start_with(view: FixedView) -> Run {
    let project = Project::open(&project_folder(std::iter::empty())).expect("the demo opens");
    let courtyard = Destination::of_key(Some(&project), FIRST_LEVEL);
    let mut app = game_at(project, courtyard).resource(view).into_app();
    let step = app.world().resource::<FixedTime>().step();
    app.insert_resource(Clock::with_frames_of(step));
    let mut run = Run { app, loads: true };
    run.frames(2);
    run
}

/// Where the eye is drawn in the world, and the direction in which it looks.
fn eye(run: &mut Run) -> (Vec3, Vec3) {
    let camera = run.entity("Camera");
    let (at, rotation) = drawn(run, camera);
    (at, rotation * Vec3::NEG_Z)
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

/// Where the renderer draws an entity, and how it is turned: at its world transform, moved
/// with the nearest entity above it, or itself, that the last fixed step moved, to the place
/// between the last two steps (REQ-PHYS-003).
fn drawn(run: &Run, entity: Entity) -> (Vec3, Quat) {
    let world = run.app.world();
    let global = world
        .get::<GlobalTransform>(entity)
        .expect("a world transform");
    let (_, rotation, position) = global.matrix().to_scale_rotation_translation();
    let poses = world.resource::<StepPoses>();
    let part = world.resource::<FixedTime>().interpolation();
    let mut current = Some(entity);
    while let Some(moving) = current {
        let transform = world.get::<Transform>(moving).expect("a transform");
        let between = poses.drawn(moving, transform, part);
        if let (Some(to), Some(from)) = (between, poses.after(moving, transform)) {
            let turn = to.rotation * from.rotation.inverse();
            return (
                to.position + turn * (position - from.position),
                turn * rotation,
            );
        }
        current = world.get::<Parent>(moving).map(|parent| parent.0);
    }
    (position, rotation)
}

/// The keys of someone who types while the game opens: `D` held, which walks to the side,
/// and `Space` pressed every forty frames, which jumps.
fn typing(frame: u64) -> Vec<WindowReport> {
    let key = |key, pressed| WindowReport::Key { key, pressed };
    let mut reports = Vec::new();
    if frame == 3 {
        reports.push(key(KeyCode::D, true));
    }
    match frame % 40 {
        0 => reports.push(key(KeyCode::Space, true)),
        1 => reports.push(key(KeyCode::Space, false)),
        _ => {}
    }
    reports
}

/// The demo with the fixed view up to [`PICTURE_FRAME`], with frames of these lengths, in
/// turn, and with the reports that `keys` gives for each frame. Gives where the eye is
/// drawn then, and how it is turned.
fn eye_at_picture_frame(lengths: &[Duration], keys: fn(u64) -> Vec<WindowReport>) -> (Vec3, Quat) {
    let mut run = start_with(VIEW);
    let mut lengths = lengths.iter().cycle();
    loop {
        let frame = run.app.world().resource::<Time>().frame_count();
        if frame >= PICTURE_FRAME {
            break;
        }
        let length = *lengths.next().expect("frame lengths");
        run.app
            .world_mut()
            .resource_mut::<Clock>()
            .set_frame(length);
        run.frame(&keys(frame + 1));
    }
    let camera = run.entity("Camera");
    drawn(&run, camera)
}

#[test]
fn req_demo_001_two_runs_give_the_same_camera_at_the_picture_frame() {
    let step = Duration::from_secs(1) / 60;
    let steady = eye_at_picture_frame(&[step], |_| Vec::new());
    // A display that does not keep to the fixed step, and keys that reach the window of the
    // game.
    let uneven = [7, 23, 16, 31, 11, 19].map(Duration::from_millis);
    let typed = eye_at_picture_frame(&uneven, typing);

    let towards = (VIEW.target - VIEW.eye).normalize();
    for (at, rotation) in [steady, typed] {
        assert!(at.distance(VIEW.eye) < 1e-5, "the eye is drawn at {at}");
        let ahead = rotation * Vec3::NEG_Z;
        assert!(
            ahead.distance(towards) < 1e-5,
            "the eye looks along {ahead}"
        );
    }
    assert_eq!(steady, typed, "two runs draw the eye at two places");
}

#[test]
fn req_demo_001_keys_do_not_move_the_player_under_a_fixed_view() {
    let mut run = start_with(VIEW);
    run.frames(10);
    let before = run.position("Player");

    run.play(&[
        common::Act::Hold(KeyCode::W, 30),
        common::Act::WalkAndJump {
            walk: KeyCode::A,
            frames: 30,
            at: 5,
        },
        common::Act::Wait(30),
    ]);

    assert_eq!(run.position("Player"), before);
}
