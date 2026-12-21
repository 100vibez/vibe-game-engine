//! Each piece of the courtyard alone: walking, looking, jumping, carrying, the plate, the
//! gate and the exit. The game runs without a window, one fixed step in each frame, with
//! the keys and the mouse given frame by frame.

mod common;

use common::{look_down, look_up, turn_left, Act, Run};
use vibe_demo::bindings::{bindings_file, default_bindings};
use vibe_demo::player::yaw_and_pitch;
use vibe_engine::assets::project::Project;
use vibe_engine::prelude::*;

/// Where the centre of the player is while it stands on the ground of the courtyard.
const STANDING: f32 = 0.92;

/// Four metres in a second, at 60 frames in a second.
const METRES_IN_A_FRAME: f32 = 4.0 / 60.0;

/// Half the height of the collider of the box, which is that of the wooden crate.
const BOX_HALF_HEIGHT: f32 = 0.175;

fn near(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn the_player_walks_where_it_looks() {
    let mut run = Run::start();
    let start = run.position("Player");

    run.play(&[Act::Hold(KeyCode::W, 60)]);
    let ahead = run.position("Player");
    assert!(
        near(ahead.z, start.z - 60.0 * METRES_IN_A_FRAME, 0.01),
        "{ahead:?}"
    );
    assert!(near(ahead.x, start.x, 0.01), "{ahead:?}");

    run.play(&[turn_left(90.0), Act::Hold(KeyCode::W, 30)]);
    let left = run.position("Player");
    assert!(
        near(left.x, ahead.x - 30.0 * METRES_IN_A_FRAME, 0.01),
        "{left:?}"
    );
    assert!(near(left.z, ahead.z, 0.01), "{left:?}");
    assert!(near(left.y, STANDING, 0.01), "{left:?}");
}

#[test]
fn the_mouse_turns_the_view_and_not_the_capsule() {
    let mut run = Run::start();

    run.play(&[turn_left(90.0), look_down(30.0)]);

    let player = run.entity("Player");
    let capsule = run.app.world().get::<Transform>(player).map(|t| t.rotation);
    assert_eq!(capsule, Some(Quat::IDENTITY));
    let view = run
        .player()
        .view
        .expect("the camera under the player is its view");
    let rotation = run
        .app
        .world()
        .get::<Transform>(view)
        .expect("a camera")
        .rotation;
    let (yaw, pitch) = yaw_and_pitch(rotation);
    assert!(near(yaw, 90f32.to_radians(), 1e-4), "{yaw}");
    assert!(near(pitch, -30f32.to_radians(), 1e-4), "{pitch}");
}

#[test]
fn a_jump_lifts_the_player_a_metre_and_it_lands() {
    let mut run = Run::start();

    run.play(&[Act::Tap(KeyCode::Space)]);
    let mut highest = run.position("Player").y;
    for _ in 0..60 {
        run.frames(1);
        highest = highest.max(run.position("Player").y);
    }

    assert!(near(highest, STANDING + 1.0, 0.05), "{highest}");
    assert!(near(run.position("Player").y, STANDING, 0.01));
    assert!(run.character().grounded);
}

/// Puts the player on the ledge, a metre and a half from the box, looking at it.
fn at_the_box() -> Run {
    let mut run = Run::start();
    run.put("Player", Vec3::new(-4.5, 0.7 + STANDING, -6.0));
    run.play(&[turn_left(90.0), look_down(38.0), Act::Wait(5)]);
    run
}

#[test]
fn the_player_picks_up_the_box_carries_it_and_drops_it() {
    let mut run = at_the_box();

    run.play(&[Act::Tap(KeyCode::E), Act::Wait(30)]);
    assert!(run.carries_the_box());
    let lifted = run.position("Box");
    assert!(lifted.y > 1.2, "the box is held up: {lifted:?}");

    // It follows the player, two metres back.
    run.play(&[Act::Hold(KeyCode::S, 30), Act::Wait(30)]);
    let carried = run.position("Box");
    assert!(run.carries_the_box());
    assert!(
        near(carried.x - lifted.x, 2.0, 0.1),
        "{lifted:?} {carried:?}"
    );

    run.play(&[Act::Tap(KeyCode::E), Act::Wait(90)]);
    assert!(!run.carries_the_box());
    let dropped = run.position("Box");
    assert!(
        near(dropped.y, 0.7 + BOX_HALF_HEIGHT, 0.02),
        "on the ledge: {dropped:?}"
    );
}

#[test]
fn a_box_out_of_reach_is_not_picked_up() {
    let mut run = Run::start();

    run.play(&[Act::Tap(KeyCode::E), Act::Wait(5)]);

    assert!(!run.carries_the_box());
}

#[test]
fn a_thrown_box_flies_away_from_the_player() {
    let mut run = at_the_box();
    run.play(&[Act::Tap(KeyCode::E), look_up(38.0), Act::Wait(30)]);
    let held = run.position("Box");

    run.play(&[Act::Tap(KeyCode::F), Act::Wait(5)]);

    // Thrown at eight metres in a second: more than half a metre in five frames.
    assert!(!run.carries_the_box());
    let flying = run.position("Box");
    assert!(held.x - flying.x > 0.6, "{held:?} {flying:?}");
}

#[test]
fn the_box_on_the_plate_opens_the_gate_and_taking_it_off_closes_it() {
    let mut run = Run::start();
    let closed = run.position("Gate");
    assert!(!run.plate_pressed());

    run.put("Box", Vec3::new(3.0, 0.5, -11.0));
    run.frames(30);
    assert!(run.plate_pressed());
    // 3.05 metres at two metres in a second.
    run.frames(100);
    assert_eq!(run.gate_open(), 1.0);
    assert!(near(run.position("Gate").y, closed.y - 3.05, 1e-3));

    run.put("Box", Vec3::new(3.0, 0.5, -2.0));
    run.frames(10);
    assert!(!run.plate_pressed());
    run.frames(100);
    assert_eq!(run.gate_open(), 0.0);
    assert_eq!(run.position("Gate"), closed);
}

#[test]
fn the_player_on_the_plate_presses_it() {
    let mut run = Run::start();

    run.put("Player", Vec3::new(3.0, 0.1 + STANDING, -11.0));
    run.frames(10);

    assert!(run.character().grounded);
    assert!(run.plate_pressed());
}

#[test]
fn the_closed_gate_stops_the_player() {
    let mut run = Run::start();
    run.put("Player", Vec3::new(0.0, STANDING, -14.0));

    run.play(&[Act::Hold(KeyCode::W, 60)]);

    // The face of the gate is at -16, and the capsule has a radius of 0.3 metres.
    let stopped = run.position("Player");
    assert!(stopped.z > -16.0 + 0.3 - 0.05, "{stopped:?}");
    assert_eq!(run.scene(), "Courtyard");
}

#[test]
fn entering_the_exit_changes_to_the_archive() {
    let mut run = Run::start();
    assert_eq!(run.scene(), "Courtyard");

    run.put("Player", Vec3::new(0.0, STANDING, -21.0));
    run.frames(3);
    assert_eq!(run.scene(), "Archive");
    assert!(run.player().view.is_some());
    assert_eq!(run.gate_open(), 0.0);
    let lever = run.entity("Lever");
    assert!(
        !run.app
            .world()
            .get::<vibe_demo::Lever>(lever)
            .expect("switch")
            .powered
    );
}

/// The file of the project has the defaults, so that a player who changes it starts from
/// them.
#[test]
fn the_bindings_file_of_the_project_has_the_defaults() {
    let project = Project::open(&vibe_demo::project_folder(std::iter::empty()));
    let file = bindings_file(&project.expect("the demo opens"));

    let text = std::fs::read_to_string(&file).expect("the project has a file of bindings");

    assert_eq!(text, default_bindings().to_json());
}

#[test]
fn the_standalone_room_still_leads_back_to_the_courtyard() {
    let mut run = Run::start();
    let file = run
        .app
        .world()
        .resource::<Project>()
        .scene_file("Scenes/Room.vscene")
        .expect("room");
    run.app
        .world_mut()
        .resource_mut::<Scenes>()
        .change_to(SceneSource::File(file));
    run.frames(3);
    assert_eq!(run.scene(), "Room");
    assert!(run.player().view.is_some());
    run.put("Player", Vec3::new(0., STANDING, -4.));
    run.frames(3);
    assert_eq!(run.scene(), "Courtyard");
    assert!(!run.plate_pressed());
}

#[path = "pieces/platform.rs"]
mod platform;
#[path = "pieces/stack.rs"]
mod stack;
#[path = "pieces/summit.rs"]
mod summit;

#[path = "pieces/recovery.rs"]
mod recovery;
