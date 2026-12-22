//! The acts of the player in each level, which the recording of each level and the
//! recording of the whole game are made from (REQ-DEMO-016, REQ-DEMO-011, REQ-DEMO-018).

use vibe_engine::prelude::*;

use super::{look_down, look_up, turn_left, turn_right, Act};

/// The Courtyard from its start to the middle of the gate, turned to it: walk to the ledge,
/// jump onto it, pick up the box, carry it onto the plate and wait while the gate opens.
#[must_use]
pub fn courtyard_to_the_gate() -> Vec<Act> {
    vec![
        // From the start to the ledge, and onto it: nine metres ahead, a quarter turn to the
        // left, and a jump while walking on to the box.
        Act::Hold(KeyCode::W, 135),
        turn_left(90.0),
        Act::WalkAndJump {
            walk: KeyCode::W,
            frames: 68,
            at: 8,
        },
        // Picks up the box, which is ahead of the player and below its eye.
        look_down(38.0),
        Act::Tap(KeyCode::E),
        Act::Wait(10),
        // Back, off the ledge and to the plate, with the box in front.
        look_up(38.0),
        turn_right(180.0),
        Act::Hold(KeyCode::W, 113),
        turn_left(90.0),
        Act::Hold(KeyCode::W, 51),
        Act::Wait(20),
        // Drops the box onto the plate, and waits while the gate opens.
        Act::Tap(KeyCode::E),
        Act::Wait(120),
        // To the middle of the gate, and turned to it.
        turn_left(90.0),
        Act::Hold(KeyCode::W, 45),
        turn_right(90.0),
    ]
}

/// The Archive from its start to its exit: both boxes onto their plates, the lever, and on
/// through the lit rooms into the exit to the Tower, whose step ends the walk.
#[must_use]
pub fn archive() -> Vec<Act> {
    use Act::{Hold, Tap, Wait};
    use KeyCode::{A, D, E, S, W};
    let mut acts = vec![Wait(30), Hold(W, 141), Hold(A, 27)];
    for side in 0..2 {
        if side == 1 {
            acts.extend([Hold(S, 47), Hold(D, 54)]);
        }
        acts.extend([
            look_down(42.),
            Tap(E),
            Wait(12),
            look_up(42.),
            Wait(10),
            Hold(W, 47),
            look_down(56.),
            Wait(20),
            Tap(E),
            look_up(56.),
            Wait(90),
        ]);
    }
    acts.extend([
        Hold(A, 27),
        Hold(W, 143),
        turn_left(26.56),
        look_down(5.5),
        Tap(E),
        look_up(5.5),
        turn_right(26.56),
        Hold(W, 277),
    ]);
    acts
}

/// The Tower from its start to the last switch: the stacks, the climb, the ride on the
/// platform, and Use at the summit.
#[must_use]
pub fn tower() -> Vec<Act> {
    use Act::{Hold, Tap, Wait, WalkAndJump};
    use KeyCode::{A, D, E, S, W};
    let jump = |walk, frames| WalkAndJump {
        walk,
        frames,
        at: 0,
    };
    vec![
        Wait(30),
        look_down(36.87),
        Tap(E),
        Wait(15),
        Hold(A, 30),
        Wait(18),
        Tap(E),
        Hold(D, 54),
        Tap(E),
        Wait(12),
        Hold(S, 6),
        look_up(26.87),
        Wait(16),
        Hold(A, 54),
        Wait(16),
        Tap(E),
        Wait(45),
        look_up(10.),
        Hold(A, 22),
        jump(W, 30),
        Wait(32),
        jump(D, 22),
        Wait(35),
        jump(W, 35),
        Wait(35),
        Hold(W, 115),
        Wait(1800),
        Hold(W, 51),
        Wait(10),
        Tap(E),
    ]
}

/// The End: Next to the last page of the credits, so that every page is shown once, then
/// down to Main menu and a moment on the title.
#[must_use]
pub fn the_end() -> Vec<Act> {
    use Act::{Tap, Wait};
    use KeyCode::{ArrowDown, Enter};
    let turns = vibe_demo::credits::demo_pages().len() - 1;
    let mut acts = vec![Wait(60)];
    for _ in 0..turns {
        acts.extend([Tap(Enter), Wait(30)]);
    }
    acts.extend([
        Tap(ArrowDown),
        Tap(ArrowDown),
        Wait(10),
        Tap(Enter),
        Wait(60),
    ]);
    acts
}

/// The whole game, from the title: Start, the Courtyard into its exit, which its last step
/// with the walk enters, the Archive, the Tower and the End back to the title.
#[must_use]
pub fn whole_game() -> Vec<Act> {
    let mut acts = vec![Act::Wait(30), Act::Tap(KeyCode::Enter)];
    acts.extend(courtyard_to_the_gate());
    acts.push(Act::Hold(KeyCode::W, 157));
    acts.extend(archive());
    acts.extend(tower());
    acts.extend(the_end());
    acts
}
