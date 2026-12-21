//! REQ-DEMO-011 c4. Input only, through the same path as Courtyard.
mod common;
use common::{look_down, look_up, Act, Run};
use vibe_demo::EndRequested;
use vibe_engine::ecs::EventReader;
use vibe_engine::input::InputRecording;
use vibe_engine::prelude::*;

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/recordings/tower.json");

fn acts() -> Vec<Act> {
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

#[derive(Default)]
struct Requests(Vec<EndRequested>);
resource!(Requests);

fn count(mut events: EventReader<EndRequested>, mut seen: ResMut<Requests>) {
    seen.0.extend(events.read().cloned());
}

fn start() -> Run {
    let mut run = Run::from_scene(common::tower());
    // The summit asks for the End, which the project does not have yet: no load to wait for.
    run.loads = false;
    run.app.insert_resource(Requests::default());
    run.app.add_system_in(Phase::Derive, count);
    run.frames(2);
    run
}

#[test]
#[ignore = "writes tests/recordings/tower.json from the acts"]
fn make_the_tower_recording() {
    start().record(&acts()).write_file(FILE).expect("recording");
}

#[test]
fn req_demo_011_the_tower_file_records_the_acts() {
    assert!(
        InputRecording::read_file(FILE).expect("tower") == start().record(&acts()),
        "regenerate the Tower recording"
    );
}

#[derive(PartialEq, Debug)]
struct Frame {
    positions: [Vec3; 4],
    support: Option<Entity>,
    carried: Option<Entity>,
    requests: usize,
}

fn check(run: &mut Run, step: u64, frame: &Frame) {
    let holding = match step {
        32..98 => Some(run.entity("Crate1")),
        155..264 => Some(run.entity("Crate2")),
        _ => None,
    };
    assert_eq!(frame.carried, holding, "step {step}");
    let [player, lower, upper, lift] = frame.positions;
    if step == 310 {
        assert!(lower.distance(Vec3::Y * 0.4) < 0.02);
        assert!(upper.distance(Vec3::Y * 1.2) < 0.05);
    }
    let floor = match step {
        390 => "Crate3",
        440 => "Crate2",
        520 => "HighStep",
        650..=2440 => "Lift",
        2505 => "Summit",
        _ => "",
    };
    if !floor.is_empty() {
        assert_eq!(frame.support, Some(run.entity(floor)), "step {step}");
    }
    if (650..=2440).contains(&step) {
        assert!((player - lift - Vec3::Y * 1.04).length() < 0.2);
    }
    for (at, stop) in [(650, "Board"), (1500, "Crown"), (2440, "Landing")] {
        if at == step {
            assert!(lift.distance(run.position(stop)) < 0.001);
        }
    }
    assert_eq!(frame.requests, usize::from(step == 2505), "step {step}");
}

fn replay() -> Vec<Frame> {
    let mut run = start();
    let mut frames = Vec::new();
    let failure = run.play_recording(
        InputRecording::read_file(FILE).expect("tower"),
        |run, step| {
            let state = run.character();
            let positions = ["Player", "Crate1", "Crate2", "Lift"].map(|name| run.position(name));
            let carried = run.player().carrying;
            let requests = &run.app.world().resource::<Requests>().0;
            if let Some(request) = requests.first() {
                assert!(request.file.ends_with("Scenes/End.vscene"));
            }
            let frame = Frame {
                positions,
                support: state.ground,
                carried,
                requests: requests.len(),
            };
            assert_eq!(step, frames.len() as u64);
            check(run, step, &frame);
            frames.push(frame);
        },
    );
    assert_eq!(failure, None);
    frames
}

#[test]
fn req_demo_011_the_tower_climb_repeats() {
    let first = replay();
    assert_eq!(first.last().expect("frames").requests, 1);
    let next = replay();
    assert_eq!(first.len(), next.len());
    for (a, b) in first.iter().zip(next) {
        assert_eq!(a, &b);
    }
}
