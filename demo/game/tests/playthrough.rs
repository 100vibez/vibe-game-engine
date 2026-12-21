//! The courtyard is played from the start to the exit from a recording of input, as a player
//! would: walk to the ledge, jump onto it, pick up the box, carry it onto the plate, walk
//! through the gate that opens, and into the exit to the Archive.
//!
//! The recording is the file `tests/recordings/courtyard.json`, which the engine's
//! `InputPlayer` plays (REQ-INPUT-015). It is made from the acts written below, by the engine's
//! `InputRecorder`; when the level or the acts change, it is made again with
//!
//! ```text
//! cargo test -p vibe-demo --test playthrough -- --ignored make_the_recording
//! ```
//!
//! The game runs without a window, one fixed step in each frame, and reads no clock of the
//! machine. The same recording gives the same run on the same kind of processor only, because
//! the physics is not made the same across kinds (#600): so the tests check what the run
//! reaches, and compare two runs of one process with each other, never with positions written
//! down on another machine.

mod common;

use common::{look_down, look_up, turn_left, turn_right, Act, Run};
use vibe_engine::input::InputRecording;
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

/// Through the gate and into the exit. The Archive loads about 30 frames before the walk ends,
/// so that a run a little slower still reaches the exit; the player walks about two metres
/// into the Archive in those remaining frames.
fn to_the_exit() -> Vec<Act> {
    vec![Act::Hold(KeyCode::W, 190)]
}

/// All the acts, from the start to the exit.
fn script() -> Vec<Act> {
    [
        to_the_box(),
        pick_up(),
        to_the_plate(),
        drop_and_wait(),
        to_the_gate(),
        to_the_exit(),
    ]
    .concat()
}

/// The file of the recording, in this crate.
const RECORDING: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/recordings/courtyard.json"
);

/// The recording that the file keeps.
fn recording() -> InputRecording {
    InputRecording::read_file(RECORDING).expect("the recording of the courtyard is read")
}

/// The acts recorded from the start of the demo.
fn record_the_script() -> InputRecording {
    Run::start().record(&script())
}

/// Makes the file of the recording again from the acts above. It is ignored by `cargo test`;
/// run it when the level or the acts change, with
/// `cargo test -p vibe-demo --test playthrough -- --ignored make_the_recording`.
#[test]
#[ignore = "writes tests/recordings/courtyard.json; run it to make the recording again"]
fn make_the_recording() {
    record_the_script()
        .write_file(RECORDING)
        .expect("the recording is written");
}

#[test]
fn the_recording_is_that_of_the_acts() {
    assert!(
        recording() == record_the_script(),
        "tests/recordings/courtyard.json is not the recording of the acts: make it again with \
         `cargo test -p vibe-demo --test playthrough -- --ignored make_the_recording`"
    );
}

/// What a run of the recording reached, and in which frame of the recording.
#[derive(Debug, Default, PartialEq)]
struct Reached {
    /// The player stood on the ledge.
    on_the_ledge: Option<u64>,
    /// The player carried the box.
    carried: Option<u64>,
    /// The box was on the plate.
    pressed: Option<u64>,
    /// The gate was open all the way, and where the player and the box were then.
    open: Option<(u64, Vec3, Vec3)>,
    /// The Archive was loaded.
    archive: Option<u64>,
    /// Where the player was after the last frame.
    end: Option<Vec3>,
}

impl Reached {
    /// Notes what the run reached in this frame for the first time.
    fn note(&mut self, run: &mut Run, frame: u64) {
        if run.scene() != "Courtyard" {
            self.archive = self.archive.or((run.scene() == "Archive").then_some(frame));
            return;
        }
        let player = run.position("Player");
        let on_the_ledge = player.y > 0.7 + 0.9 && run.character().grounded;
        self.on_the_ledge = self.on_the_ledge.or(on_the_ledge.then_some(frame));
        self.carried = self.carried.or(run.carries_the_box().then_some(frame));
        self.pressed = self.pressed.or(run.plate_pressed().then_some(frame));
        if self.open.is_none() && run.gate_open() == 1.0 {
            self.open = Some((frame, player, run.position("Box")));
        }
    }
}

/// Plays the recording from the start of the demo, and gives what the run reached.
fn play_the_recording() -> Reached {
    let mut run = Run::start();
    assert_eq!(run.scene(), "Courtyard");
    let mut reached = Reached::default();
    let failure = run.play_recording(recording(), |run, frame| reached.note(run, frame));
    assert_eq!(failure, None);
    reached.end = Some(run.position("Player"));
    assert_eq!(run.scene(), "Archive", "the exit leads to the Archive");
    reached
}

#[test]
fn the_courtyard_is_played_from_the_recording_to_the_exit() {
    let reached = play_the_recording();
    let frame = |name, frame: Option<u64>| frame.unwrap_or_else(|| panic!("{name}: {reached:?}"));
    let on_the_ledge = frame("onto the ledge", reached.on_the_ledge);
    let carried = frame("the box is picked up", reached.carried);
    let pressed = frame("the box is on the plate", reached.pressed);
    let open = frame("the gate opens", reached.open.map(|(frame, _, _)| frame));
    let archive = frame("the exit leads to the Archive", reached.archive);
    assert!(
        on_the_ledge < carried && carried < pressed && pressed < open && open < archive,
        "in the order of the level: {reached:?}"
    );
}

#[test]
fn the_recording_ends_the_same_each_time() {
    assert_eq!(play_the_recording(), play_the_recording());
}
