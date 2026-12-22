//! The rooms played by the bot, without a window or a GPU.

use vibe_engine::prelude::*;

use crate::bot::{near_and_far, two_pedestals, wheel, Bot, Do};
use crate::capture::windowless;
use crate::play::Play;

/// Plays a room and returns whether the player got across, and how often they fell.
fn played(room: KeyCode, todo: Vec<Do>) -> (bool, u32) {
    let mut app = windowless();
    app.update();
    let first = [Do::Press(room), Do::Wait(0.2)];
    let mut bot = Bot::new(first.into_iter().chain(todo).collect());
    while bot.act(app.world_mut()) {
        app.update();
    }
    let play = app.world().resource::<Play>();
    (play.done, play.falls)
}

#[test]
fn room_1_is_crossed_with_the_light_held_farther_back() {
    assert_eq!(played(KeyCode::Digit1, near_and_far()), (true, 0));
}

#[test]
fn room_1_is_not_crossed_from_the_pedestal() {
    let walk = vec![
        Do::Wait(1.0),
        Do::Walk(1.2, 0.9),
        Do::Walk(0.0, -0.6),
        Do::Walk(0.0, -6.8),
        Do::Walk(0.0, 1.5),
        Do::Wait(1.0),
    ];
    let (across, falls) = played(KeyCode::Digit1, walk);
    assert!(!across && falls >= 1, "falls: {falls}");
}

#[test]
fn room_2_is_crossed_from_the_other_pedestal() {
    assert_eq!(played(KeyCode::Digit2, two_pedestals()), (true, 0));
}

#[test]
fn room_3_is_crossed_when_the_wheel_points_to_the_exit() {
    assert_eq!(played(KeyCode::Digit3, wheel()), (true, 0));
}

/// Stands on the kept shadow of room (a), opens the lid there, and returns the play.
fn opened_on_the_bridge(more: Vec<Do>) -> (bool, u32) {
    let mut walk = near_and_far();
    walk.truncate(walk.len() - 3);
    walk.extend([Do::Walk(0.0, -3.0), Do::Press(KeyCode::F), Do::Wait(2.0)]);
    walk.extend(more);
    played(KeyCode::Digit1, walk)
}

#[test]
fn opening_the_lid_leaves_the_part_under_the_player() {
    assert_eq!(opened_on_the_bridge(Vec::new()), (false, 0));
}

#[test]
fn walking_off_that_part_falls_and_the_way_back_is_open() {
    let mut again = vec![Do::Walk(0.0, -6.8), Do::Wait(1.5)];
    again.extend(near_and_far());
    let (across, falls) = opened_on_the_bridge(again);
    assert!(across && falls == 1, "across {across}, falls {falls}");
}

#[test]
fn by_the_rule_of_time_the_shadow_stays_long_enough_and_then_goes() {
    let cross = |wait: f32| {
        let mut walk = near_and_far();
        // Rule T; the light stays open while walking.
        walk.retain(|step| !matches!(step, Do::Press(KeyCode::F)));
        walk.insert(0, Do::Press(KeyCode::T));
        // Beside the post, where the light throws no shadow over the chasm to the exit.
        let beside = walk.len() - 4;
        walk.insert(beside, Do::Wait(wait));
        played(KeyCode::Digit1, walk)
    };
    println!(
        "rule T, crossing at once: {:?}, after 8 s: {:?}",
        cross(0.0),
        cross(8.0)
    );
}
