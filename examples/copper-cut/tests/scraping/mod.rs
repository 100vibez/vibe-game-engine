//! The car that scrapes along a face of a pack: where the face is, how the car is put beside
//! it, and what the scrape found.
#![allow(dead_code)]

use copper_cut::collision::{self, Range, Solids};
use copper_cut::driving::Controls;
use copper_cut::route::{self, Route};
use copper_cut::sim::Sim;
use vibe_engine::physics::{PhysicsWorld, QueryFilter, VehicleState, Velocity};
use vibe_engine::prelude::*;

/// The middle of the car is this far from a face when a scrape begins: 1.1 m of body and
/// 1.2 m of air.
pub const APART: f32 = 2.3;
/// A wheel carries about 3.5 kN when the car stands.
pub const SHARE: f32 = 3_495.0;

pub const HELD: Controls = Controls {
    steer: 0.0,
    throttle: 0.0,
    brake: 1.0,
};

/// The route and the solid things of the pack that `COPPER_ROUTE` names.
pub fn pack() -> Option<(Route, Solids)> {
    let Some(folder) = route::folder() else {
        println!("COPPER_ROUTE names no pack: this drive was NOT run");
        return None;
    };
    let route = route::read(&folder).expect("the route of the pack");
    let solids = collision::read(&collision::folder_of(&folder)).expect("its solid things");
    Some((route, solids))
}

/// The solid things with the ranges whose name begins with one of `named` as hulls: the
/// triangles of each cell of 4 m, with a copy of their corners 0.5 m behind them, are one
/// hull. A hull has no seams, so it says what the shape alone does to the car.
pub fn as_hulls(solids: &Solids, named: &[&str]) -> Solids {
    let mut other = Solids {
        ranges: Vec::new(),
        trunks: solids.trunks.clone(),
    };
    for range in &solids.ranges {
        if named.iter().any(|name| range.id.starts_with(name)) {
            other.ranges.extend(hulls_of(range));
        } else {
            other.ranges.push(range.clone());
        }
    }
    other
}

pub fn hulls_of(range: &Range) -> Vec<Range> {
    let mut cells = std::collections::BTreeMap::<[i32; 3], Vec<Vec3>>::new();
    for triangle in &range.triangles {
        let [a, b, c] = triangle.map(|corner| range.positions[corner as usize]);
        let Some(normal) = (b - a).cross(c - a).try_normalize() else {
            continue;
        };
        let cell = ((a + b + c) / 12.0).floor().to_array().map(|at| at as i32);
        let corners = cells.entry(cell).or_default();
        corners.extend([a, b, c].iter().flat_map(|&at| [at, at - normal * 0.5]));
    }
    let hull = |(number, positions): (usize, Vec<Vec3>)| Range {
        id: format!("{}-hull-{number}", range.id),
        positions,
        triangles: Vec::new(),
        is_convex: true,
        ..range.clone()
    };
    cells.into_values().enumerate().map(hull).collect()
}

/// The car among the solid things of the pack, after the steps in which they are made: a
/// ray finds a collider from the step after the one in which it was made. Says how long the
/// making took.
pub fn among(route: &Route, solids: &Solids) -> Sim {
    let start = std::time::Instant::now();
    let mut sim = Sim::on_solids(solids, route.start);
    sim.course = Some(route.course.clone());
    sim.step(HELD);
    println!(
        "the solid things stood after {:.0} ms",
        start.elapsed().as_secs_f64() * 1000.0
    );
    sim.step(HELD);
    sim
}

pub fn ray(sim: &Sim, from: Vec3, along: Vec3, reach: f32) -> Option<(f32, Vec3)> {
    let world = sim.app.world().resource::<PhysicsWorld>();
    let filter = QueryFilter::new().excluding(sim.car);
    let hit = world.ray_cast_filtered(from, along, reach, true, &filter)?;
    Some((hit.distance, hit.normal))
}

/// The middle of the lane at a station, 0.7 m over the road, and how the road is turned.
pub fn lane_at(route: &Route, station: f64) -> (Vec3, Quat) {
    let at = route.recovery(station);
    (at.position + at.rotation * Vec3::Y * 0.7, at.rotation)
}

/// How far the first solid thing is from the middle of the lane at a station, 0.7 m over the
/// road, to a side (-1 the left, 1 the right), and how its face leans (the height of its
/// normal).
pub fn face(sim: &Sim, route: &Route, station: f64, side: f32) -> Option<(f32, f32)> {
    let (over, turn) = lane_at(route, station);
    let (far, normal) = ray(sim, over, turn * Vec3::X * side, 40.0)?;
    Some((far, normal.y))
}

/// How high the origin of the car is over the ground under it, in metres.
pub fn clearance(sim: &Sim) -> f32 {
    let at = sim.transform().position;
    ray(sim, at + Vec3::Y, Vec3::NEG_Y, 30.0).map_or(29.0, |(far, _)| far - 1.0)
}

/// What a drive against something found.
#[derive(Debug, Default)]
pub struct Scrape {
    /// How far the car rose over the ground under it, over where it stood, in mm.
    pub rise_mm: f32,
    /// The steps in which no wheel had ground.
    pub in_the_air: u32,
    /// The largest load of a wheel, in shares of the car at rest.
    pub load: f32,
    /// The hardest loss of speed in one step, in m/s.
    pub blow: f32,
    /// The speed at the end, in m/s, and the way it went, in m.
    pub after: (f32, f32),
    /// The farthest station of the route that it came to.
    pub farthest: f64,
}

/// Puts the car at a place on the ground, turned, lets it stand for a second with the brake
/// on, and lets it roll from a speed for three seconds.
pub fn roll(sim: &mut Sim, place: (Vec3, Quat), speed: f32) -> Scrape {
    roll_seen(sim, place, speed, &mut |_| ())
}

/// The same, with somebody who looks at the car when it rolls off and after each step.
pub fn roll_seen(
    sim: &mut Sim,
    (at, turn): (Vec3, Quat),
    speed: f32,
    look: &mut dyn FnMut(&Sim),
) -> Scrape {
    let down = ray(sim, at + Vec3::Y * 3.0, Vec3::NEG_Y, 30.0).expect("ground at the place");
    let stood = Transform::from_position(at + Vec3::Y * (3.05 - down.0)).with_rotation(turn);
    sim.app.world_mut().insert(sim.car, stood);
    sim.app.world_mut().insert(sim.car, Velocity::default());
    sim.place = None;
    for _ in 0..60 {
        sim.step(HELD);
    }
    let (rest, from) = (clearance(sim), sim.transform().position);
    sim.launch(speed);
    let mut found = Scrape::default();
    for _ in 0..180 {
        let before = sim.velocity().length();
        sim.step(Controls::default());
        look(sim);
        found.blow = found.blow.max(before - sim.velocity().length());
        found.rise_mm = found.rise_mm.max((clearance(sim) - rest) * 1000.0);
        let loads = sim.loads();
        found.load = loads
            .into_iter()
            .fold(found.load, |most, load| most.max(load / SHARE));
        let state = sim.app.world().get::<VehicleState>(sim.car);
        let wheels = state.map_or(&[][..], |state| &state.wheels);
        if wheels.iter().all(|wheel| wheel.ground.is_none()) {
            found.in_the_air += 1;
        }
        found.farthest = found.farthest.max(sim.surveyed());
    }
    found.after = (
        sim.velocity().length(),
        sim.transform().position.distance(from),
    );
    found
}

/// The car beside the face that is to a side of the road at a station, turned towards it by
/// an angle, at a speed.
pub fn scrape(sim: &mut Sim, route: &Route, place: (f64, f32), way: (f32, f32)) -> Scrape {
    scrape_seen(sim, route, place, way, &mut |_| ())
}

/// The same, with somebody who looks at the car after each step.
pub fn scrape_seen(
    sim: &mut Sim,
    route: &Route,
    (station, side): (f64, f32),
    way: (f32, f32),
    look: &mut dyn FnMut(&Sim),
) -> Scrape {
    let (far, lean) = face(sim, route, station, side).expect("a face beside the road");
    assert!(
        lean.abs() < 0.35,
        "at {station} the ray met ground, not a face: {lean}"
    );
    let (over, along) = lane_at(route, station);
    let at = over + along * Vec3::X * side * (far - APART);
    let turn = Quat::from_axis_angle(along * Vec3::Y, -side * way.0.to_radians()) * along;
    roll_seen(sim, (at, turn), way.1, look)
}
