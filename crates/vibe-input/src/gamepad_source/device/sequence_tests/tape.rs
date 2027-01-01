//! The recording that plays in a sequence, and what a game reads that plays one.

use vibe_core::{FixedTime, GamepadChange};

use super::game::{plain, player, pull, read, south, Read, PULLED};
use super::machine::{report, IDS};
use crate::{InputRecording, StepsWait};

/// The frame of the tape in which South is pressed.
pub(super) const PRESSED: u64 = 2;

/// The frame of the tape before which its load is, if it has one.
pub(super) const LOAD: u64 = 3;

pub(super) fn load() -> crate::loads::Wait {
    let text = format!(r#"{{"step":{LOAD},"destination":"town","occurrence":0}}"#);
    serde_json::from_str(&text).expect("a load")
}

/// A recording of four frames. Its gamepad has the number of the first one of the machine. It
/// pulls the trigger in the second frame, presses South in the third, and holds both to the end.
pub(super) fn tape(with_loads: bool) -> InputRecording {
    let mut made = InputRecording::new(FixedTime::default().step());
    made.waits = with_loads.then(Vec::new);
    for change in [GamepadChange::Connected, pull(PULLED), south(true)] {
        made.push_frame(vec![report(IDS[0], change)]);
    }
    made.push_frame(Vec::new());
    made
}

/// What a game without a machine reads in a frame of the tape.
pub(super) fn clean(frame: u64) -> Read {
    let trigger = if frame > 0 { PULLED } else { 0.0 };
    let (is_down, is_new) = (frame >= PRESSED, frame == PRESSED);
    Read {
        in_hand: Some(IDS[0]),
        pads: vec![(IDS[0], trigger, is_down, is_new, false)],
    }
}

/// What a game without a machine reads in the steps of a recording. Each load takes `frames`
/// frames, and so does its first picture, after the first step.
pub(super) fn replay(recording: InputRecording, frames: usize) -> Vec<Read> {
    let mut app = plain();
    let waits = recording.waits.clone();
    let count = recording.frame_count();
    match waits {
        Some(_) => player(&mut app).play_with_loads(recording),
        None => player(&mut app).play(recording),
    }
    let mut all = Vec::new();
    for step in 0..count {
        let is_load = |waits: &Vec<_>| {
            waits
                .iter()
                .any(|wait: &crate::loads::Wait| wait.step == step)
        };
        if waits.as_ref().is_some_and(is_load) {
            let visit = player(&mut app).loads().request("town");
            (0..frames).for_each(|_| app.update());
            player(&mut app).loads().ready(&visit);
        }
        if step == 1 && frames > 0 {
            app.insert_resource(StepsWait);
            (0..frames).for_each(|_| app.update());
            app.world_mut().remove_resource::<StepsWait>();
        }
        app.update();
        all.push(read(&app));
    }
    all
}
