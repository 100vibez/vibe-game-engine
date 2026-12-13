//! The courtyard is played from the start to the exit, by the keys and the mouse given frame
//! by frame, as a player would: walk to the ledge, jump onto it, pick up the box, carry it
//! onto the plate, walk through the gate that opens, and into the exit to the room.
//!
//! The game runs without a window, one fixed step in each frame, and reads no clock of the
//! machine, so each run is the same. Once input can be recorded (#565), the same playthrough
//! is played from a recorded file.

mod common;

use common::{look_down, look_up, turn_left, turn_right, Act, Run};
use vibe_engine::prelude::*;

/// From the start to the ledge, and onto it: nine metres ahead, a quarter turn to the left,
/// and a jump while walking on to the box.
fn to_the_box() -> Vec<Act> {
    vec![
        Act::Hold(KeyCode::W, 135),
        turn_left(90.0),
        Act::WalkAndJump {
            walk: KeyCode::W,
            frames: 68,
            at: 8,
        },
    ]
}

/// Picks up the box, which is ahead of the player and below its eye.
fn pick_up() -> Vec<Act> {
    vec![look_down(38.0), Act::Tap(KeyCode::E), Act::Wait(10)]
}

/// Back, off the ledge and to the plate, with the box in front.
fn to_the_plate() -> Vec<Act> {
    vec![
        look_up(38.0),
        turn_right(180.0),
        Act::Hold(KeyCode::W, 113),
        turn_left(90.0),
        Act::Hold(KeyCode::W, 51),
        Act::Wait(20),
    ]
}

/// Drops the box onto the plate, and waits while the gate opens.
fn drop_and_wait() -> Vec<Act> {
    vec![Act::Tap(KeyCode::E), Act::Wait(120)]
}

/// To the middle of the gate, and turned to it.
fn to_the_gate() -> Vec<Act> {
    vec![turn_left(90.0), Act::Hold(KeyCode::W, 45), turn_right(90.0)]
}

/// Through the gate and into the exit.
fn to_the_exit() -> Vec<Act> {
    vec![Act::Hold(KeyCode::W, 160)]
}

#[test]
fn the_courtyard_is_played_from_the_start_to_the_exit() {
    let mut run = Run::start();
    assert_eq!(run.scene(), "Courtyard");
    assert!(!run.plate_pressed());
    assert_eq!(run.gate_open(), 0.0);

    run.play(&to_the_box());
    let on_the_ledge = run.position("Player");
    assert!(on_the_ledge.y > 0.7 + 0.9, "on the ledge: {on_the_ledge:?}");
    assert!(run.character().grounded);

    run.play(&pick_up());
    assert!(run.carries_the_box());

    run.play(&to_the_plate());
    assert!(run.carries_the_box(), "the box is carried to the plate");
    assert!(!run.plate_pressed());
    assert_eq!(run.gate_open(), 0.0);

    run.play(&drop_and_wait());
    assert!(!run.carries_the_box());
    assert!(run.plate_pressed(), "the box is on the plate");
    assert_eq!(run.gate_open(), 1.0);

    run.play(&to_the_gate());
    assert_eq!(run.scene(), "Courtyard");
    run.play(&to_the_exit());
    assert_eq!(run.scene(), "Room", "the exit leads to the room");
}

/// Plays the courtyard to the gate, and gives where the player and the box are then.
fn play_to_the_gate() -> (Vec3, Vec3) {
    let mut run = Run::start();
    for acts in [
        to_the_box(),
        pick_up(),
        to_the_plate(),
        drop_and_wait(),
        to_the_gate(),
    ] {
        run.play(&acts);
    }
    (run.position("Player"), run.position("Box"))
}

#[test]
fn the_playthrough_ends_the_same_each_time() {
    assert_eq!(play_to_the_gate(), play_to_the_gate());
}
