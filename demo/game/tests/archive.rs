//! REQ-DEMO-016 c7. Fixed steps start at zero. No fetched assets or window.
//! Regenerate with cargo test -p vibe-demo --test archive -- --ignored make_recording.

mod common;

use common::{look_down, look_up, turn_left, turn_right, Act, Run};
use std::sync::Mutex;
use vibe_demo::{Door, Lever, PoweredLight, PressurePlate};
use vibe_engine::ecs::EventReader;
use vibe_engine::input::InputRecording;
use vibe_engine::physics::CollisionStarted;
use vibe_engine::prelude::*;

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/recordings/archive.json");
const SWITCH: u64 = 854;
const EXIT: u64 = 1134;

fn script() -> Vec<Act> {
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
        // One step in the Tower: a load of a recording resumes at a step (REQ-INPUT-020).
        Wait(1),
    ]);
    acts
}

#[test]
#[ignore = "writes the recording of the Archive"]
fn make_recording() {
    Run::archive()
        .record(&script())
        .write_file(FILE)
        .expect("record the Archive");
}

// The scene queue is private. Observe the actual exit system's change request
// and the physics event independently, without loading the next level.
struct Requests(Mutex<Vec<String>>);
static REQUESTS: Requests = Requests(Mutex::new(Vec::new()));

impl log::Log for Requests {
    fn enabled(&self, meta: &log::Metadata<'_>) -> bool {
        meta.target() == "vibe_demo::exit"
    }

    fn log(&self, record: &log::Record<'_>) {
        if self.enabled(record.metadata()) {
            self.0
                .lock()
                .expect("requests")
                .push(record.args().to_string());
        }
    }

    fn flush(&self) {}
}

struct Sensor {
    player: Entity,
    exit: Entity,
    touches: usize,
}
vibe_engine::resource!(Sensor);

fn observe(mut sensor: ResMut<Sensor>, mut starts: EventReader<CollisionStarted>) {
    sensor.touches = starts
        .read()
        .filter(|hit| {
            let pair = [hit.entity_a, hit.entity_b];
            pair.contains(&sensor.player) && pair.contains(&sensor.exit)
        })
        .count();
}

#[derive(Debug, PartialEq)]
struct Step {
    player: Vec3,
    boxes: [Vec3; 2],
    carrying: Option<Entity>,
    pressed: [bool; 2],
    gate: f32,
    power: bool,
    door: f32,
    lit: [bool; 14],
}

fn read<T: Component + Clone>(run: &mut Run, name: &str) -> T {
    let entity = run.entity(name);
    run.app
        .world()
        .get::<T>(entity)
        .expect("game component")
        .clone()
}

fn step(run: &mut Run, lamps: &[Entity; 14]) -> Step {
    Step {
        player: run.position("Player"),
        boxes: ["BoxLeft", "BoxRight"].map(|name| run.position(name)),
        carrying: run.player().carrying,
        pressed: ["PlateLeft", "PlateRight"].map(|name| read::<PressurePlate>(run, name).pressed),
        gate: run.gate_open(),
        power: read::<Lever>(run, "Lever").powered,
        door: read::<Door>(run, "PowerDoor").open,
        lit: lamps.map(|lamp| run.app.world().get::<PoweredLight>(lamp).expect("lamp").lit),
    }
}

fn check_boxes(run: &mut Run, frame: u64, now: &Step) {
    let boxes = ["BoxLeft", "BoxRight"].map(|name| run.entity(name));
    assert_ne!(boxes[0], boxes[1]);
    let held = match frame {
        202..=295 => Some(boxes[0]),
        493..=586 => Some(boxes[1]),
        _ => None,
    };
    assert_eq!(now.carrying, held, "step {frame}");
    for (i, name) in ["PlateLeft", "PlateRight"].into_iter().enumerate() {
        if frame == [296, 587][i] || frame == 819 {
            let at = run.position(name);
            let d = now.boxes[i] - at;
            assert!(
                d.x.abs() < 0.5 && d.z.abs() < 0.8 && (d.y - 0.225).abs() < 0.04,
                "step {frame} {d}"
            );
            assert!(now.pressed[i]);
        }
    }
    if frame == 819 {
        assert_eq!(now.gate, 1.);
        let ground = run.character().ground;
        for plate in ["PlateLeft", "PlateRight"] {
            assert_ne!(ground, Some(run.entity(plate)));
        }
    }
}

fn check_step(run: &mut Run, frame: u64, now: &Step) {
    check_boxes(run, frame, now);
    // Door near faces minus the capsule radius along the direction of travel.
    assert_eq!(now.player.z <= -16.95, frame >= 819);
    assert_eq!(now.power, frame >= SWITCH);
    assert_eq!(now.door > 0., frame >= SWITCH);
    assert_eq!(now.player.z <= -35.45, frame >= 1103);
    if frame >= 1103 {
        assert_eq!(now.door, 1.);
    }
    for (i, on) in now.lit.iter().enumerate() {
        assert_eq!(
            *on,
            frame >= SWITCH + 9 * (i as u64 + 1),
            "lamp {i} step {frame}"
        );
    }
    let count = usize::from(frame == EXIT);
    assert_eq!(
        run.app.world().resource::<Sensor>().touches,
        count,
        "step {frame}"
    );
    let mut requests = REQUESTS.0.lock().expect("requests");
    assert_eq!(requests.len(), count, "step {frame}");
    for path in requests.drain(..) {
        assert!(
            path.replace('\\', "/")
                .ends_with("/Content/Scenes/Tower.vscene"),
            "{path}"
        );
    }
}

fn replay(input: InputRecording) -> Vec<Step> {
    let mut run = Run::archive();
    let sensor = Sensor {
        player: run.entity("Player"),
        exit: run.entity("Exit"),
        touches: 0,
    };
    run.app.insert_resource(sensor);
    run.app.add_system_in(Phase::Update, observe);
    let lamps = std::array::from_fn(|i| run.entity(&format!("ReadingLamp{i:02}")));
    let mut steps = Vec::new();
    let failure = run.play_recording(input, |run, frame| {
        if frame > EXIT {
            return;
        }
        assert_eq!(frame, steps.len() as u64);
        let now = step(run, &lamps);
        check_step(run, frame, &now);
        steps.push(now);
    });
    assert_eq!(failure, None);
    assert_eq!(steps.len() as u64, EXIT + 1);
    assert_eq!(run.scene(), "Tower");
    steps
}

#[test]
fn req_demo_016_the_recorded_route_reaches_the_tower_twice_at_the_same_step() {
    let input = || InputRecording::read_file(FILE).expect("Archive input");
    assert!(
        input() == Run::archive().record(&script()),
        "regenerate the recording"
    );
    log::set_logger(&REQUESTS).expect("capture exit requests");
    log::set_max_level(log::LevelFilter::Info);
    let first = replay(input());
    for (i, (a, b)) in first.iter().zip(replay(input())).enumerate() {
        assert_eq!(*a, b, "step {i}");
    }
}
