//! The car against what is solid: a wall, a trunk and the edge of the ground. It must not
//! pass, at the speed of a town and at the speed of the straight.

use copper_cut::boom::{free, Boom, Going, Look, Way, BALL, FRONT, HUB, NEAR};
use copper_cut::car::{BODY, NOSE};
use copper_cut::collision::{Range, Solids, Trunk};
use copper_cut::driving::Controls;
use copper_cut::rise::Rise;
use copper_cut::road::surface;
use copper_cut::sim::Sim;
use vibe_engine::physics::PhysicsWorld;
use vibe_engine::prelude::*;

const FULL: Controls = Controls {
    steer: 0.0,
    throttle: 1.0,
    brake: 0.0,
};
/// Where the thing stands that the car drives into: metres before the car, along its nose.
const AHEAD: f32 = 60.0;

/// A level ground: 40 m wide, from 20 m behind the car to `to` metres before it.
fn ground(to: f32) -> Range {
    let (half, behind) = (20.0, 20.0);
    Range {
        id: "ground".to_owned(),
        kind: "road".to_owned(),
        surface: surface::ASPHALT,
        is_convex: false,
        positions: vec![
            Vec3::new(-half, 0.0, behind),
            Vec3::new(half, 0.0, behind),
            Vec3::new(half, 0.0, -to),
            Vec3::new(-half, 0.0, -to),
        ],
        triangles: vec![[0, 1, 2], [0, 2, 3]],
    }
}

/// A closed box, as a pack gives a wall: its eight corners and twelve triangles, seen from
/// outside against the clock.
fn solid(id: &str, low: Vec3, high: Vec3, is_convex: bool) -> Range {
    let corner = |n: u32| {
        let pick = |bit: u32, low: f32, high: f32| if n & bit == 0 { low } else { high };
        Vec3::new(
            pick(1, low.x, high.x),
            pick(2, low.y, high.y),
            pick(4, low.z, high.z),
        )
    };
    let faces = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    Range {
        id: id.to_owned(),
        kind: "wall".to_owned(),
        surface: surface::SLOPE,
        is_convex,
        positions: (0..8).map(corner).collect(),
        triangles: faces
            .iter()
            .flat_map(|face| [[face[0], face[1], face[2]], [face[0], face[2], face[3]]])
            .collect(),
    }
}

/// A wall across the way, 0.3 m thick and 1 m high: the least that the form of a pack allows.
fn wall(is_convex: bool) -> Range {
    let low = Vec3::new(-20.0, 0.0, -AHEAD - 0.3);
    solid("wall", low, Vec3::new(20.0, 1.0, -AHEAD), is_convex)
}

/// What a drive against a thing found.
#[derive(Debug, Clone, Copy)]
struct Found {
    /// How fast the car was when its nose was a metre before the thing, in m/s.
    arrived: f32,
    /// The farthest that the nose came along the way, in metres from the start.
    farthest: f32,
    /// How fast the car is at the end, in m/s.
    left: f32,
    /// How high the middle of the car came, in metres.
    highest: f32,
}

/// Drives straight at full throttle for some seconds, from a speed.
fn drive(solids: &Solids, from: f32, seconds: u32) -> Found {
    let mut sim = Sim::on_solids(solids, Transform::default());
    for _ in 0..60 {
        sim.step(Controls::default());
    }
    sim.launch(from);
    let mut found = Found {
        arrived: 0.0,
        farthest: 0.0,
        left: 0.0,
        highest: 0.0,
    };
    for _ in 0..seconds * 60 {
        sim.step(FULL);
        let at = sim.transform();
        // The nose of the body, wherever the car points by now.
        let nose = at.position + at.forward() * NOSE;
        if found.farthest < AHEAD - 1.0 {
            found.arrived = sim.speed();
        }
        found.farthest = found.farthest.max(-nose.z).max(-at.position.z);
        found.highest = found.highest.max(at.position.y);
    }
    found.left = sim.velocity().length();
    found
}

#[test]
fn without_a_wall_the_car_drives_on() {
    // The control of the tests below: the same ground and the same drive, nothing in the way.
    let solids = Solids {
        ranges: vec![ground(400.0)],
        trunks: vec![],
    };
    let found = drive(&solids, 30.0, 4);
    assert!(found.farthest > AHEAD + 60.0, "{found:?}");
}

#[test]
fn the_car_does_not_pass_a_wall() {
    for is_convex in [false, true] {
        for from in [0.0, 30.0, 60.0] {
            let solids = Solids {
                ranges: vec![ground(400.0), wall(is_convex)],
                trunks: vec![],
            };
            let found = drive(&solids, from, 6);
            println!("wall, convex {is_convex}, from {from} m/s: {found:?}");
            assert!(found.arrived > from.max(20.0) - 1.0, "{found:?}");
            // The nose does not come 10 cm into a wall of 30 cm.
            assert!(found.farthest < AHEAD + 0.1, "{from} m/s: {found:?}");
            // And the car does not climb over it.
            assert!(found.highest < 0.6, "{from} m/s: {found:?}");
        }
    }
}

/// How deep the axis of a trunk is inside the outline of the body, in metres: 0 outside.
fn inside(car: &Transform, trunk: Vec3) -> f32 {
    let local = car.rotation.inverse() * (trunk - car.position);
    let (wide, _, long, _) = BODY;
    let side = wide / 2.0 - local.x.abs();
    let front = NOSE + local.z;
    let rear = (long - NOSE) - local.z;
    side.min(front).min(rear).max(0.0)
}

#[test]
fn the_car_does_not_pass_a_trunk() {
    // A trunk of 0.2 m radius: before the middle of the nose, and before its right corner.
    for aside in [0.0, 0.9] {
        for from in [0.0, 30.0, 60.0] {
            let trunk = Trunk {
                foot: Vec3::new(aside, 0.0, -AHEAD),
                radius: 0.2,
                height: 3.0,
            };
            let solids = Solids {
                ranges: vec![ground(400.0)],
                trunks: vec![trunk],
            };
            let mut sim = Sim::on_solids(&solids, Transform::default());
            for _ in 0..60 {
                sim.step(Controls::default());
            }
            sim.launch(from);
            let mut deepest: f32 = 0.0;
            for _ in 0..6 * 60 {
                sim.step(FULL);
                deepest = deepest.max(inside(&sim.transform(), trunk.foot));
            }
            let (at, speed) = (sim.transform().position, sim.velocity().length());
            println!(
                "trunk {aside} m aside, from {from} m/s: deepest {deepest}, at {at}, {speed} m/s"
            );
            // The axis of the trunk is never inside the body: the body is stopped by its bark,
            // 0.2 m before.
            assert!(deepest < 0.01, "{aside} m, {from} m/s: {deepest} m inside");
            if aside == 0.0 {
                // Met in the middle, the car stays before it.
                assert!(-at.z < AHEAD, "{from} m/s: at {at}");
            }
        }
    }
}

#[test]
fn the_car_does_not_pass_the_stop_at_the_edge_of_the_ground() {
    // The ground ends 60 m ahead, and a bank of 1.5 m stands on its edge.
    let bank = Vec3::new(-20.0, -1.0, -AHEAD - 2.0);
    let bank = solid("stop", bank, Vec3::new(20.0, 1.5, -AHEAD), false);
    for from in [0.0, 30.0, 60.0] {
        let solids = Solids {
            ranges: vec![ground(AHEAD), bank.clone()],
            trunks: vec![],
        };
        let found = drive(&solids, from, 6);
        println!("stop at the edge, from {from} m/s: {found:?}");
        assert!(found.farthest < AHEAD + 0.1, "{from} m/s: {found:?}");
    }
}

#[test]
fn a_car_that_leaves_the_ground_is_known_at_once() {
    // A ground that ends 60 m ahead with nothing after it, as the old road ends at its side.
    let solids = Solids {
        ranges: vec![ground(AHEAD)],
        trunks: vec![],
    };
    let mut sim = Sim::on_solids(&solids, Transform::default());
    for _ in 0..60 {
        sim.step(Controls::default());
    }
    assert!(sim.is_over_ground());
    sim.launch(30.0);
    let mut left = None;
    for _ in 0..4 * 60 {
        sim.step(FULL);
        let at = sim.transform().position;
        if -at.z < AHEAD - 0.6 {
            assert!(sim.is_over_ground(), "over the ground at {at}");
        }
        if !sim.is_over_ground() {
            left = Some(at);
            break;
        }
    }
    // Its middle is not two steps of 0.6 m beyond the edge, and it has not fallen a hand yet.
    let left = left.expect("the car left the ground");
    assert!(-left.z < AHEAD + 1.2, "{left}");
    assert!(left.y > -0.1, "{left}");
}

/// The way of a boom from over a place on the road to an eye.
fn way(at: Vec3, end: Vec3) -> Way {
    Way {
        hub: at + Vec3::Y * HUB,
        corner: None,
        end,
    }
}

/// Where the near camera is behind a car, on a free way and as its boom has it.
fn camera(sim: &Sim, boom: &mut Boom) -> (Vec3, Vec3) {
    let at = sim.transform();
    let level = Vec3::new(at.forward().x, 0.0, at.forward().z).normalize();
    let (eye, _) = NEAR.at(0.0).boom(level, (0.0, 0.0), &Look::default());
    let world = sim.app.world().resource::<PhysicsWorld>();
    let wanted = at.position + eye;
    let way = way(at.position, wanted);
    let eye = boom.eye((world, sim.car), way, Going::default(), 1.0 / 60.0);
    (wanted, eye)
}

#[test]
fn the_camera_stays_before_a_wall_behind_the_car() {
    // A wall of 6 m, 4 m behind the middle of the car: the camera would be 5.6 m behind.
    let behind = solid(
        "wall",
        Vec3::new(-20.0, 0.0, 4.0),
        Vec3::new(20.0, 6.0, 4.3),
        false,
    );
    let solids = Solids {
        ranges: vec![ground(100.0), behind],
        trunks: vec![],
    };
    let mut sim = Sim::on_solids(&solids, Transform::default());
    for _ in 0..60 {
        sim.step(Controls::default());
    }
    let (wanted, eye) = camera(&sim, &mut Boom::default());
    assert!(wanted.z > 5.5, "{wanted}");
    // The ball of the boom is before the wall, and not farther from it than a hand.
    assert!(eye.z < 4.0 - BALL && eye.z > 4.0 - BALL - 0.12, "{eye}");
    // It is on the line from the car to where it would be.
    let hub = sim.transform().position + Vec3::Y * HUB;
    let off = (eye - hub).normalize().dot((wanted - hub).normalize());
    assert!(off > 0.9999, "{off}");
}

#[test]
fn the_camera_before_the_car_rises_over_a_nose_at_a_wall() {
    // A wall of 12 m, a hand before the nose: there is no room for the camera before the car.
    let before = NOSE + 0.1;
    let wall = solid(
        "wall",
        Vec3::new(-20.0, 0.0, -before - 0.3),
        Vec3::new(20.0, 12.0, -before),
        false,
    );
    let place = |ranges: Vec<Range>| {
        let trunks = vec![];
        let mut sim = Sim::on_solids(&Solids { ranges, trunks }, Transform::default());
        for _ in 0..60 {
            sim.step(Controls::default());
        }
        let at = sim.transform().position;
        let (eye, _) = FRONT
            .at(0.0)
            .boom(Vec3::NEG_Z, (0.0, 0.0), &Look::default());
        let world = sim.app.world().resource::<PhysicsWorld>();
        let mut rise = Rise::default();
        let still = Going::default();
        let risen = rise.way((world, sim.car), way(at, at + eye), &still, 1.0 / 60.0);
        (
            rise.part(),
            risen.is_free(world, sim.car) / risen.long(),
            risen.end - at,
        )
    };
    let (part, free, eye) = place(vec![ground(100.0), wall]);
    assert!(part > 0.5 && free > 0.99, "{part} of the rise, {free} free");
    assert!(eye.y > 5.0 && eye.z > -before + BALL, "{eye}");
    // On a free road it does not rise.
    let (part, _, eye) = place(vec![ground(100.0)]);
    assert!(part < 1.0e-6 && eye.y < 1.2, "{part}, {eye}");
}

#[test]
fn reversing_into_a_wall_the_camera_comes_in_and_goes_out_again() {
    let behind = solid(
        "wall",
        Vec3::new(-20.0, 0.0, 20.0),
        Vec3::new(20.0, 6.0, 20.3),
        false,
    );
    let solids = Solids {
        ranges: vec![ground(100.0), behind],
        trunks: vec![],
    };
    let mut sim = Sim::on_solids(&solids, Transform::default());
    let mut boom = Boom::default();
    let reverse = Controls {
        brake: 1.0,
        ..Controls::default()
    };
    let mut shortest = f32::MAX;
    for step in 0..10 * 60 {
        sim.step(if step < 60 {
            Controls::default()
        } else {
            reverse
        });
        let (_, eye) = camera(&sim, &mut boom);
        // Never in the wall, never under the ground.
        assert!(eye.z < 20.0 - BALL + 0.001, "step {step}: {eye}");
        assert!(eye.y > BALL - 0.001, "step {step}: {eye}");
        shortest = shortest.min(eye.z - sim.transform().position.z);
    }
    // The tail stands at the wall, and the camera is over the tail.
    let tail = sim.transform().position.z + (BODY.2 - NOSE);
    assert!((tail - 20.0).abs() < 0.1, "{tail}");
    assert!(shortest < 2.2, "{shortest}");
    // Driven away from it, the camera is back where it belongs within two seconds.
    for _ in 0..3 * 60 {
        sim.step(FULL);
        camera(&sim, &mut boom);
    }
    let (wanted, eye) = camera(&sim, &mut boom);
    assert!(eye.distance(wanted) < 0.05, "{eye} for {wanted}");
}

#[test]
fn the_camera_goes_before_what_came_between_two_frames_and_not_through_it() {
    // A pillar behind the car. The camera was at its left and would now be at its right:
    // the line of the boom is free at both places.
    let pillar = solid(
        "pillar",
        Vec3::new(-0.2, 0.0, 6.8),
        Vec3::new(0.2, 6.0, 7.2),
        false,
    );
    let solids = Solids {
        ranges: vec![ground(100.0), pillar],
        trunks: vec![],
    };
    let mut sim = Sim::on_solids(&solids, Transform::default());
    for _ in 0..60 {
        sim.step(Controls::default());
    }
    let world = sim.app.world().resource::<PhysicsWorld>();
    let datum = sim.transform().position;
    let (left, right) = (Vec3::new(-2.0, 3.2, 7.0), Vec3::new(2.0, 3.2, 7.0));
    let mut boom = Boom::default();
    let mut to = |end: Vec3| {
        let way = way(datum, datum + end);
        boom.eye((world, sim.car), way, Going::default(), 1.0 / 60.0)
    };
    let first = to(left);
    assert!(first.distance(datum + left) < 1.0e-4, "{first}");
    let second = to(right);
    // It is at the right, nearer to the car than the pillar, and the way to it was free.
    assert!(second.x > 1.0 && second.z < 6.8 - BALL, "{second}");
    assert!((free(world, sim.car, first, second).0 - 1.0).abs() < 1.0e-6);
}
