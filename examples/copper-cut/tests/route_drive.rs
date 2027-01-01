//! The car on the route of a pack, with the solid things of the pack: driven from the start
//! to the end in its lane, and driven off the road to both sides.
//!
//! The pack is not in the repository. These drives are ignored without it, and
//! run with `COPPER_ROUTE=<pack> cargo test -p copper-cut --test route_drive -- --ignored`.

use copper_cut::collision::{self, Solids};
use copper_cut::driving::Controls;
use copper_cut::route::{self, Route};
use copper_cut::sim::Sim;
use vibe_engine::physics::Velocity;
use vibe_engine::prelude::*;

const FULL: Controls = Controls {
    steer: 0.0,
    throttle: 1.0,
    brake: 0.0,
};

fn pack() -> (Route, Solids) {
    let folder = route::folder().expect("COPPER_ROUTE names the folder of the pack");
    let route = route::read(&folder).expect("the route of the pack");
    let solids = collision::read(&collision::folder_of(&folder)).expect("its solid things");
    (route, solids)
}

/// The car at the start of a route, standing on its wheels.
fn at_the_start(route: &Route, solids: &Solids) -> Sim {
    let mut sim = Sim::on_solids(solids, route.start);
    sim.course = Some(route.course.clone());
    for _ in 0..120 {
        sim.step(Controls::default());
    }
    sim
}

#[test]
#[ignore = "needs the pack of Fern Weir, which is not in the repository: COPPER_ROUTE=<pack>"]
fn the_car_stands_at_the_start_of_the_route_in_its_lane() {
    let (route, solids) = pack();
    let mut sim = at_the_start(&route, &solids);
    let settled = sim.transform().position;
    for _ in 0..180 {
        sim.step(Controls::default());
    }
    let moved = sim.transform().position.distance(settled);
    assert!(moved < 0.01, "it moved {moved} m");
    assert!(sim.is_over_ground());
    let (_, right) = sim.place.expect("the car is on the road");
    assert!((right - route.lane).abs() < 0.05, "{right} m right");
    assert!(sim.surveyed().abs() < 0.5, "station {}", sim.surveyed());
    let loads = sim.loads();
    assert!(loads.iter().all(|load| *load > 2500.0), "{loads:?}");
}

/// What a drive along the lane found.
#[derive(Debug, Default)]
struct Along {
    /// The seconds it took, the station at its end, and the highest speed in m/s.
    run: (f64, f64, f32),
    /// The farthest from the middle of the lane in metres, and the station of it.
    aside: (f64, f64),
    /// The hardest loss of speed in one step in m/s, and the station of it.
    blow: (f32, f64),
    /// The deepest that a wheel went in, in metres, and the station of it.
    deepest: (f32, f64),
}

/// Drives the route in its lane at a pace, from the start to 5 m before its end.
fn along(route: &Route, solids: &Solids, pace: f64) -> Along {
    let mut sim = at_the_start(route, solids);
    sim.line = (route.lane, Some(pace));
    let (mut found, mut steps) = (Along::default(), 0_u32);
    while sim.surveyed() < route.end - 5.0 && steps < 60 * 400 {
        let before = sim.speed();
        sim.step_with_autopilot();
        steps += 1;
        let station = sim.surveyed();
        assert!(sim.is_over_ground(), "no ground under the car at {station}");
        let (_, right) = sim.place.expect("the car is on the road");
        if (right - route.lane).abs() > found.aside.0 {
            found.aside = ((right - route.lane).abs(), station);
        }
        if before - sim.speed() > found.blow.0 {
            found.blow = (before - sim.speed(), station);
        }
        let travel = sim.travel().into_iter().fold(0.0, f32::max);
        if travel > found.deepest.0 {
            found.deepest = (travel, station);
        }
        found.run.2 = found.run.2.max(sim.speed());
    }
    found.run = (f64::from(steps) / 60.0, sim.surveyed(), found.run.2);
    found
}

#[test]
#[ignore = "needs the pack of Fern Weir, which is not in the repository: COPPER_ROUTE=<pack>"]
fn the_car_drives_the_route_from_the_start_to_the_end_in_its_lane() {
    let (route, solids) = pack();
    for pace in [14.0, 25.0] {
        let found = along(&route, &solids, pace);
        println!("pace {pace} m/s to {}: {found:?}", route.end);
        assert!(found.run.1 >= route.end - 5.0, "it came to {}", found.run.1);
        // In its lane of 3.3 m: a body of 2.2 m has 0.55 m to each side.
        assert!(found.aside.0 < 0.55, "from the lane: {:?}", found.aside);
        // Nothing on the road stops it: full braking is 0.18 m/s in a step.
        assert!(
            found.blow.0 < 0.5,
            "a loss of speed in a step: {:?}",
            found.blow
        );
    }
}

/// Puts the car on the road at a station, turned 60 degrees away from it to a side (-1 the
/// left, 1 the right), at 25 m/s with the pedal down for 6 s. Returns how far from the
/// middle of the road it came, in metres.
fn off_the_road(sim: &mut Sim, route: &Route, station: f64, side: f32) -> f64 {
    let mut at = route.recovery(station);
    at.rotation = Quat::from_rotation_y(-side * 60.0_f32.to_radians()) * at.rotation;
    sim.app.world_mut().insert(sim.car, at);
    sim.app.world_mut().insert(sim.car, Velocity::default());
    sim.place = None;
    sim.step(Controls::default());
    sim.launch(25.0);
    let mut farthest = 0.0_f64;
    for step in 0..6 * 60 {
        sim.step(FULL);
        let (_, right) = sim.place.expect("the car is on the road");
        assert!(
            sim.is_over_ground(),
            "from station {station}, side {side}: no ground after {step} steps, {right} m \
             from the middle, at {}",
            sim.transform().position
        );
        farthest = farthest.max(right.abs());
    }
    farthest
}

#[test]
#[ignore = "needs the pack of Fern Weir, which is not in the repository: COPPER_ROUTE=<pack>"]
fn driven_off_the_road_to_either_side_the_car_stays_in_the_world() {
    let (route, solids) = pack();
    let mut sim = at_the_start(&route, &solids);
    let stations = (0..).map(|n| 30.0 + 90.0 * f64::from(n));
    let places = stations.take_while(|station| *station < route.end);
    let runs = places.flat_map(|station| [(station, -1.0_f32), (station, 1.0)]);
    let mut farthest = (0.0_f64, 0.0, 0.0);
    let mut count = 0;
    for (station, side) in runs {
        let came = off_the_road(&mut sim, &route, station, side);
        if came > farthest.0 {
            farthest = (came, station, side);
        }
        count += 1;
    }
    println!(
        "{count} drives off the road: the farthest from its middle was {:.1} m, from station \
         {:.0} to side {}",
        farthest.0, farthest.1, farthest.2
    );
    // The ground goes 44 m to each side and ends in stops.
    assert!(farthest.0 < 47.0, "{farthest:?}");
}

#[test]
#[ignore = "needs the pack of Fern Weir, which is not in the repository: COPPER_ROUTE=<pack>"]
fn the_barrier_at_the_end_of_the_drive_is_not_passed() {
    let (route, solids) = pack();
    // A pack without barriers ends where its road is drawn, and has nothing to stop at.
    let before = route.end - route.kept.1;
    assert!((before - 20.0).abs() < 1.0e-6, "the pack has no barrier");
    let mut sim = at_the_start(&route, &solids);
    // Nobody is put back within 20 m of the barrier; this drive begins 80 m before it.
    let mut nearer = route.clone();
    nearer.kept.1 = route.end;
    for pace in [10.0_f32, 25.0, 45.0] {
        // Driven along the lane into the barrier, as fast as the driver of the lane takes
        // the road there.
        sim.app
            .world_mut()
            .insert(sim.car, nearer.recovery(route.end - 80.0));
        sim.app.world_mut().insert(sim.car, Velocity::default());
        sim.place = None;
        sim.line = (route.lane, Some(f64::from(pace)));
        sim.step(Controls::default());
        sim.launch(pace.min(14.0));
        let (mut farthest, mut arrived) = (f64::MIN, 0.0_f32);
        for _ in 0..8 * 60 {
            sim.step_with_autopilot();
            assert!(sim.is_over_ground(), "no ground at {}", sim.surveyed());
            // Its speed before it met the barrier, not after it was thrown back.
            if farthest < route.end - 5.0 {
                arrived = sim.velocity().length();
            }
            farthest = farthest.max(sim.surveyed());
        }
        println!(
            "into the barrier at {:.0}: {arrived:.1} m/s 5 m before it, the middle of the car \
             came to {farthest:.2}, and it ends at {:.2} with {:.2} m/s",
            route.end,
            sim.surveyed(),
            sim.velocity().length()
        );
        assert!(arrived > 8.0, "it arrived with {arrived} m/s");
        // The middle of the car stays before the barrier: its nose is 2.4 m before it.
        assert!(farthest < route.end, "it came to {farthest}");
    }
}
