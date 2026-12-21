//! REQ-DEMO-015. Play the authored Archive without a window or fetched art.
//! Each frame advances one fixed step. Only the starting positions of an
//! attempt are arranged directly; all motion after that uses the game's input.

mod common;
#[path = "archive_plates/geometry.rs"]
mod geometry;

use common::{look_down, look_up, turn_left, Act, Run};
use geometry::{bounds, reach, Reach};
use vibe_demo::{carry::Eye, Door, Lever, Pickup, Player, PressurePlate};
use vibe_engine::advanced::PhysicsWorld;
use vibe_engine::core::WindowReport;
use vibe_engine::physics::QueryFilter;
use vibe_engine::prelude::*;

const BOXES: [&str; 2] = ["BoxLeft", "BoxRight"];
const PLATES: [&str; 2] = ["PlateLeft", "PlateRight"];

fn component<T: Component + Clone>(run: &mut Run, name: &str) -> T {
    let entity = run.entity(name);
    run.app
        .world()
        .get::<T>(entity)
        .cloned()
        .unwrap_or_else(|| panic!("{name} needs {}", std::any::type_name::<T>()))
}

fn step(run: &Run) -> f32 {
    run.app.world().resource::<FixedTime>().step().as_secs_f32()
}

fn pressed(run: &mut Run, side: usize) -> bool {
    component::<PressurePlate>(run, PLATES[side]).pressed
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Approach {
    Walk,
    Jump,
    FromBox,
}

/// Stand near the inner corner of the plate, in line with the opening.
/// The other box rests on the opposite plate. Let the gate open fully.
fn ready(run: &mut Run, side: usize, player: &Reach) {
    let other = 1 - side;
    let plate = bounds(run, PLATES[other]);
    let centre = (plate.max + plate.min) * 0.5;
    let half = bounds(run, BOXES[other]).size().y * 0.5;
    run.put(
        BOXES[other],
        Vec3::new(centre.x, plate.max.y + half, centre.z),
    );
    let start = bounds(run, PLATES[side]);
    let x = if side == 0 {
        start.max.x - 0.2
    } else {
        start.min.x + 0.2
    };
    let gate = bounds(run, "Gate");
    assert!(x > gate.min.x + player.radius && x < gate.max.x - player.radius);
    run.put(
        "Player",
        Vec3::new(x, start.max.y + player.standing, start.min.z + 0.25),
    );
    run.frames(90);
    assert!(pressed(run, side) && pressed(run, other));
    assert_eq!(run.character().ground, Some(run.entity(PLATES[side])));
    assert!((run.gate_open() - 1.0).abs() < 1e-5);
}

fn key(key: KeyCode, pressed: bool) -> WindowReport {
    WindowReport::Key { key, pressed }
}

#[derive(Default)]
struct Attempt {
    left: Option<u32>,
    blocked: Option<u32>,
    jumped: bool,
    reached: bool,
}

impl Attempt {
    fn advance(&mut self, run: &mut Run, side: usize, approach: Approach, frame: u32) {
        let mut reports = Vec::new();
        if frame == 0 {
            reports.push(key(KeyCode::W, true));
        }
        let jump = match approach {
            Approach::Walk => false,
            Approach::Jump => frame == 0,
            Approach::FromBox => run.character().ground == Some(run.entity(BOXES[side])),
        };
        if jump && !self.jumped {
            reports.push(key(KeyCode::Space, true));
            self.jumped = true;
        }
        run.frame(&reports);
        if !pressed(run, side) {
            self.left.get_or_insert(frame);
        }
        assert!(pressed(run, 1 - side));
    }
}

fn attempt(side: usize, approach: Approach) {
    let mut run = Run::archive();
    let player = reach(&mut run);
    let gate = bounds(&mut run, "Gate");
    ready(&mut run, side, &player);
    if approach == Approach::FromBox {
        // Back the dynamic box against the rising door so the character
        // cannot simply push it away instead of stepping onto it.
        let half = bounds(&mut run, BOXES[side]).size() * 0.5;
        let x = run.position("Player").x;
        run.put(
            BOXES[side],
            Vec3::new(x, half.y, gate.max.z + half.z + 0.01),
        );
        run.frames(10);
    }
    let mut trial = Attempt::default();
    let mut rose = false;
    for frame in 0..150 {
        trial.advance(&mut run, side, approach, frame);
        let top = run.position("Gate").y + gate.size().y * 0.5;
        if top > player.highest {
            trial.blocked.get_or_insert(frame);
        }
        if trial.left.is_none() || trial.left == Some(frame) {
            assert!(
                (run.gate_open() - 1.0).abs() < 1e-5,
                "the gate began closing too soon"
            );
        } else {
            assert!(run.gate_open() < 1.0, "the gate should close at s + 1");
        }
        let front = run.position("Player").z - player.radius;
        assert!(
            front >= gate.max.z - 0.001,
            "side {side}, {approach:?}, step {frame}, gate top {top}"
        );
        trial.reached |= front < gate.max.z + 0.12;
        rose |= run.character().vertical_speed > 0.0;
    }
    assert!(trial.blocked.expect("gate blocked") > trial.left.expect("left plate"));
    assert!(
        trial.reached,
        "side {side}, {approach:?} did not reach the gate"
    );
    assert_eq!(trial.jumped, approach != Approach::Walk);
    assert_eq!(rose, trial.jumped, "the jump must actually lift the player");
}

#[test]
fn req_demo_015_one_box_does_not_open_the_way_walking() {
    for side in 0..2 {
        attempt(side, Approach::Walk);
    }
}

#[test]
fn req_demo_015_one_box_does_not_open_the_way_jumping() {
    for side in 0..2 {
        attempt(side, Approach::Jump);
    }
}

#[test]
fn req_demo_015_one_box_does_not_open_the_way_jumping_from_the_second_box() {
    for side in 0..2 {
        attempt(side, Approach::FromBox);
    }
}

/// Move to the starting spot in front of each pickup, then use the real
/// carry to walk it to the plate. Lower it until just above the surface,
/// let its velocity settle and release it with Use.
fn carry(run: &mut Run, side: usize) {
    let item = BOXES[side];
    let start = run.position(item);
    let plate = bounds(run, PLATES[side]);
    let player = reach(run);
    let hold = component::<Pickup>(run, item).hold_distance;
    let half = bounds(run, item).size().y * 0.5;
    run.put(
        "Player",
        Vec3::new(start.x, player.standing, start.z + hold),
    );
    run.frames(5);
    let view = run.player().view.expect("view");
    let eye = player.standing
        + run
            .app
            .world()
            .get::<Transform>(view)
            .expect("camera")
            .position
            .y;
    let aim = (eye - run.position(item).y).atan2(hold).to_degrees();
    run.play(&[look_down(aim), Act::Tap(KeyCode::E), Act::Wait(12)]);
    assert_eq!(run.player().carrying, Some(run.entity(item)));
    let distance = run.position("Player").z - plate.max.z - player.radius - 0.15;
    let frames = (distance / player.stride).round() as u32;
    let lower = ((eye - plate.max.y - half - 0.01) / hold)
        .asin()
        .to_degrees();
    run.play(&[
        look_up(aim),
        Act::Wait(10),
        Act::Hold(KeyCode::W, frames),
        look_down(lower),
        Act::Wait(20),
    ]);
    assert_eq!(run.player().carrying, Some(run.entity(item)));
    assert!(component::<Velocity>(run, item).linear.length() < 0.05);
    run.play(&[Act::Tap(KeyCode::E), look_up(lower), Act::Wait(90)]);
    assert!(run.player().carrying.is_none());
    assert!(pressed(run, side));
}

fn solved() -> Run {
    let mut run = Run::archive();
    run.frames(30);
    carry(&mut run, 0);
    assert!(!pressed(&mut run, 1));
    assert_eq!(run.gate_open(), 0.0);
    carry(&mut run, 1);
    assert!((run.gate_open() - 1.0).abs() < 1e-5);
    run
}

#[test]
fn req_demo_015_boxes_stay_on_the_plates() {
    let mut run = solved();
    let initial = BOXES.map(|name| run.position(name));
    for _ in 0..(10.0 / step(&run)).ceil() as u32 {
        run.frames(1);
        for (side, name) in BOXES.iter().enumerate() {
            let at = run.position(name);
            let plate = bounds(&mut run, PLATES[side]);
            assert!(at.distance(initial[side]) < 0.02, "{at:?}");
            assert!(at.x > plate.min.x && at.x < plate.max.x);
            assert!(at.z > plate.min.z && at.z < plate.max.z);
            assert!(pressed(&mut run, side));
        }
        assert!((run.gate_open() - 1.0).abs() < 1e-5);
    }
}

#[test]
fn req_demo_015_two_boxes_open_the_way() {
    let mut run = solved();
    let stride = component::<Player>(&mut run, "Player").walk_speed * step(&run);
    let start = run.position("Player");
    let lever = run.position("Lever");
    // The centre line stays clear of both plates for the entire walk.
    let sideways = (start.x / stride).round() as u32;
    let forward = ((start.z - lever.z - 1.5) / stride).round() as u32;
    run.act(Act::Hold(KeyCode::A, sideways));
    run.frame(&[key(KeyCode::W, true)]);
    let plates = PLATES.map(|name| run.entity(name));
    for _ in 0..forward {
        run.frame(&[]);
        assert!(!run
            .character()
            .ground
            .is_some_and(|id| plates.contains(&id)));
        assert!((run.gate_open() - 1.0).abs() < 1e-5);
    }
    run.frame(&[key(KeyCode::W, false)]);
    let at = run.position("Player");
    assert!(
        at.z < bounds(&mut run, "Gate").min.z,
        "start {start:?}, forward {forward}, end {at:?}"
    );
    let player = run.entity("Player");
    let view = run.player().view.expect("view");
    let camera = *run.app.world().get::<Transform>(view).expect("camera");
    let towards = lever - (at + camera.position);
    run.play(&[
        turn_left((-towards.x).atan2(-towards.z).to_degrees()),
        look_down((-towards.y).atan2(towards.x.hypot(towards.z)).to_degrees()),
    ]);
    let camera = run.app.world().get::<Transform>(view).expect("camera");
    let eye = Eye::of(
        run.app.world().get::<Transform>(player).expect("player"),
        camera,
    );
    let filter = QueryFilter::new().excluding(player).without_sensors();
    let distance = component::<Player>(&mut run, "Player").reach;
    let physics = run.app.world().resource::<PhysicsWorld>();
    let hit = physics.ray_cast_filtered(eye.origin, eye.direction, distance, true, &filter);
    assert_eq!(hit.map(|hit| hit.entity), Some(run.entity("Lever")));
    assert!(!component::<Lever>(&mut run, "Lever").powered);
    run.act(Act::Tap(KeyCode::E));
    assert!(component::<Lever>(&mut run, "Lever").powered);
}
