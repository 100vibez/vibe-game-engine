//! The car held into the walls beside the road, over the places where one piece of a wall
//! ends and the next begins: it slides on, and is not stopped by the end of a piece.

use copper_cut::collision::{self, Range, Solids};
use copper_cut::driving::Controls;
use copper_cut::road::surface;
use copper_cut::route;
use copper_cut::sim::Sim;
use vibe_engine::physics::Velocity;
use vibe_engine::prelude::*;

/// Full throttle and full steering to the right.
const INTO: Controls = Controls {
    steer: -1.0,
    throttle: 1.0,
    brake: 0.0,
};
/// The speed of the car when it begins to turn into the wall, in m/s: 100 km/h.
const SPEED: f32 = 27.8;
/// More than this is a dead stop, in m/s lost in a tenth of a second: 22 km/h. The hardest
/// brake takes 1 m/s in that time.
const STOPPED: f32 = 6.0;

/// The most speed that was lost within six steps, in m/s, and how far the car had gone then.
fn held_into(sim: &mut Sim, steps: usize) -> (f32, f32, f64) {
    let from = sim.transform().position;
    let mut speeds = vec![sim.velocity().length()];
    let mut most = (0.0_f32, 0.0, 0.0);
    for _ in 0..steps {
        sim.step(INTO);
        speeds.push(sim.velocity().length());
        let before = speeds[speeds.len().saturating_sub(7)];
        let lost = before - speeds[speeds.len() - 1];
        if lost > most.0 {
            let gone = sim.transform().position.distance(from);
            most = (lost, gone, sim.surveyed());
        }
    }
    most
}

#[test]
#[ignore = "needs the pack of Fern Weir, which is not in the repository: COPPER_ROUTE=<pack>"]
fn the_wheel_held_into_a_wall_of_the_pack_does_not_stop_the_car_at_a_joint() {
    let folder = route::folder().expect("COPPER_ROUTE names the folder of the pack");
    let route = route::read(&folder).expect("the route of the pack");
    let solids = collision::read(&collision::folder_of(&folder)).expect("its solid things");
    let mut sim = Sim::on_solids(&solids, route.start);
    sim.course = Some(route.course.clone());
    let mut stopped = Vec::new();
    for (joint, begins) in [(1000.0, 945.0), (1000.0, 980.0)] {
        let at = route.recovery(begins);
        sim.app.world_mut().insert(sim.car, at);
        sim.app.world_mut().insert(sim.car, Velocity::default());
        sim.place = None;
        for _ in 0..60 {
            sim.step(Controls::default());
        }
        sim.launch(SPEED);
        let (lost, _, station) = held_into(&mut sim, 180);
        let told = format!(
            "from {begins} over the joint at {joint}: at most {lost:.1} m/s in a tenth of a second, at {station:.1}; at the end at {:.1} with {:.1} m/s",
            sim.surveyed(),
            sim.velocity().length()
        );
        println!("{told}");
        if lost > STOPPED {
            stopped.push(told);
        }
    }
    assert!(stopped.is_empty(), "{stopped:#?}");
}

/// The corners of a wall 0.55 m thick and 1.8 m high at a place along a bend to the left of
/// 120 m, whose near face is 4.15 m to the right of the middle of the road.
fn ring(along: f32) -> [Vec3; 4] {
    let turn = along / 120.0;
    let at = |out: f32, up: f32| {
        let radius = 120.0 + 4.15 + out;
        Vec3::new(radius * turn.cos() - 120.0, up, -radius * turn.sin())
    };
    [at(0.0, -0.5), at(0.55, -0.5), at(0.55, 1.3), at(0.0, 1.3)]
}

/// A piece of that wall from a place to another, closed at both ends, with a ring each metre.
fn piece(id: &str, from: f32, to: f32) -> Range {
    let last = (to - from).ceil() as u32;
    let positions = (0..=last).flat_map(|n| ring((from + n as f32).min(to)));
    let mut triangles = vec![[0, 1, 2], [0, 2, 3]];
    for n in 0..last {
        for side in 0..4 {
            let (a, b) = (n * 4 + side, n * 4 + (side + 1) % 4);
            triangles.extend([[a, a + 4, b], [b, a + 4, b + 4]]);
        }
    }
    let end = last * 4;
    triangles.extend([[end, end + 2, end + 1], [end, end + 3, end + 2]]);
    Range {
        id: id.to_owned(),
        kind: "wall".to_owned(),
        surface: surface::SLOPE,
        is_convex: false,
        positions: positions.collect(),
        triangles,
    }
}

/// A level ground of 400 m.
fn ground() -> Range {
    let corners = [(-200., -200.), (-200., 200.), (200., 200.), (200., -200.)];
    Range {
        id: "ground".to_owned(),
        kind: "ground".to_owned(),
        surface: surface::ASPHALT,
        is_convex: false,
        positions: corners.map(|(x, z)| Vec3::new(x, 0.0, z)).to_vec(),
        triangles: vec![[0, 1, 2], [0, 2, 3]],
    }
}

/// The most speed lost in a tenth of a second along a wall in a bend.
fn along(walls: Vec<Range>) -> f32 {
    let mut ranges = walls;
    ranges.push(ground());
    let trunks = Vec::new();
    let start = Transform::from_position(Vec3::new(1.65, 0.0, 0.0));
    let mut sim = Sim::on_solids(&Solids { ranges, trunks }, start);
    for _ in 0..60 {
        sim.step(Controls::default());
    }
    sim.launch(SPEED);
    let (lost, gone, _) = held_into(&mut sim, 180);
    let end = sim.transform().position.distance(start.position);
    println!("at most {lost:.1} m/s in a tenth of a second, after {gone:.1} m; {end:.1} m in all");
    lost
}

#[test]
fn a_wall_in_pieces_is_as_smooth_as_a_wall_in_one() {
    let whole = along(vec![piece("whole", -10.0, 110.0)]);
    // As in the pack: a piece begins 46 mm inside the one before it.
    let mut pieces = Vec::new();
    for n in 0..6 {
        let from = -10.0 + 20.0 * n as f32;
        pieces.push(piece(&format!("piece-{n}"), from - 0.046, from + 20.0));
    }
    let parted = along(pieces);
    assert!(whole < STOPPED, "in one piece: {whole:.1} m/s");
    assert!(parted < STOPPED, "in pieces: {parted:.1} m/s");
    assert!(
        (parted - whole).abs() < 1.0,
        "in pieces {parted:.1}, in one {whole:.1} m/s"
    );
}
