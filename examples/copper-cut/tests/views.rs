//! What every view must keep on a route: the camera is never in or behind something solid,
//! the car is in its picture, it neither jumps nor whirls, and it stays over the ground.
//!
//! These drives need a pack: `COPPER_ROUTE=<pack> cargo test --release -p copper-cut --test
//! views -- --nocapture`. Without one they say that they were not run.

mod scraping;

use copper_cut::boom::{Look, HUB};
use copper_cut::car;
use copper_cut::chase::{Chase, Seen, Shot};
use copper_cut::route::Route;
use copper_cut::sim::Sim;
use copper_cut::views::{Mount, View};
use scraping::{among, pack, scrape_seen};
use vibe_engine::core::Pose;
use vibe_engine::physics::{PhysicsWorld, QueryFilter};
use vibe_engine::prelude::*;

/// The limits, fixed before the first run. The place of the camera against the car moves at
/// most so far in a frame, in metres, and the view turns at most so far, in degrees.
const MOVES: f32 = 0.25;
const TURNS: f32 = 3.0;
/// The camera is at least so far over the ground, in metres.
const OVER_GROUND: f32 = 0.35;
/// How far before the eye the near plane is, in metres, and how wide a picture is for its
/// height.
const NEAR_PLANE: f32 = 0.1;
const WIDE: f32 = 16.0 / 9.0;
/// A boom that is shorter by more than this is told as shortened, in metres.
const SHORT: f32 = 0.05;
/// The length of a frame, in seconds.
const FRAME: f32 = 1.0 / 60.0;

/// The faults of a view, and the frames that are only counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    Solid,
    OutOfPicture,
    Moves,
    Turns,
    Low,
}

/// What was seen of one view.
struct Watched {
    view: View,
    chase: Chase,
    before: Option<(Shot, Pose)>,
    frames: u32,
    shortened: u32,
    least: f32,
    most: (f32, f32),
    /// The same way of the place of the camera without the turning of the car: how far it
    /// moves from the car in the axes of the world. It is told and not judged.
    steady: f32,
    /// Of the frames in which it moved too far, those in which it would be in or behind
    /// something if it had stayed where it was beside the car.
    forced: u32,
    /// The frames in which the camera without a boom would be in or behind something.
    bare: u32,
    lowest: f32,
    faults: Vec<(Fault, f64, f32)>,
}

impl Watched {
    fn new(view: View) -> Self {
        let mut chase = Chase::default();
        chase.choose(view);
        Self {
            view,
            chase,
            before: None,
            frames: 0,
            shortened: 0,
            least: f32::MAX,
            most: (0.0, 0.0),
            steady: 0.0,
            forced: 0,
            bare: 0,
            lowest: f32::MAX,
            faults: Vec::new(),
        }
    }

    /// One frame of the view.
    fn look(&mut self, sim: &Sim, station: f64) {
        let course = sim.course.as_ref().expect("a road");
        let world = sim.app.world().resource::<PhysicsWorld>();
        let body = Pose::of(&sim.transform());
        let car = Seen {
            entity: sim.car,
            body,
            velocity: sim.velocity(),
            station: sim.place.map(|(station, _)| station),
            seat: None,
        };
        let shot = self.chase.shot(&car, (course, world), FRAME);
        let filter = QueryFilter::new().excluding(sim.car).without_sensors();
        let hits = |from: Vec3, to: Vec3| {
            let way = to - from;
            let hit = world.ray_cast_filtered(from, way, way.length(), true, &filter);
            hit.is_some()
        };
        self.frames += 1;
        let mut found = Vec::new();
        if is_in_or_behind(&shot, &body, self.view, &hits) {
            found.push((Fault::Solid, 0.0));
        }
        if let Mount::Rig(rig) = self.view.mount() {
            let eye = rig
                .at(0.0)
                .boom(body.rotation * Vec3::NEG_Z, (0.0, 0.0), &Look::default());
            let place = body.position + eye.0;
            let bare = Shot { place, ..shot };
            self.bare += u32::from(is_in_or_behind(&bare, &body, self.view, &hits));
        }
        let is_short = self.chase.boom.short > SHORT;
        self.shortened += u32::from(is_short);
        self.least = self.least.min(shot.place.distance(body.position));
        if !is_short {
            let out = out_of_picture(&shot, &body, self.view);
            if out > 0.0 {
                found.push((Fault::OutOfPicture, out));
            }
        }
        let down = world.ray_cast_filtered(shot.place, Vec3::NEG_Y, 30.0, true, &filter);
        let over = down.map_or(30.0, |hit| hit.distance);
        self.lowest = self.lowest.min(over);
        if over < OVER_GROUND {
            found.push((Fault::Low, over));
        }
        if let Some((last, stood)) = self.before.filter(|_| !shot.is_cut) {
            let from_car =
                |shot: &Shot, body: &Pose| body.rotation.inverse() * (shot.place - body.position);
            let moved = from_car(&shot, &body).distance(from_car(&last, &stood));
            let turned = shot.turned.angle_between(last.turned).to_degrees();
            self.most = (self.most.0.max(moved), self.most.1.max(turned));
            let offset = |shot: &Shot, body: &Pose| shot.place - body.position;
            let steady = offset(&shot, &body).distance(offset(&last, &stood));
            self.steady = self.steady.max(steady);
            if moved > MOVES {
                let place = body.position + offset(&last, &stood);
                let stayed = Shot { place, ..shot };
                let is_forced = is_in_or_behind(&stayed, &body, self.view, &hits);
                self.forced += u32::from(is_forced);
                println!(
                    "      {} at {station:.1} m: moved {moved:.3} m, {steady:.3} in the world, \
                     the car at {:.1} m/s turned {:.2} deg, shortened by {:.2} m, forced: {is_forced}",
                    self.view.name(),
                    car.velocity.length(),
                    body.rotation.angle_between(stood.rotation).to_degrees(),
                    self.chase.boom.short,
                );
                found.push((Fault::Moves, moved));
            }
            if turned > TURNS {
                found.push((Fault::Turns, turned));
            }
        }
        self.before = Some((shot, body));
        let told = found.into_iter().map(|(fault, by)| (fault, station, by));
        self.faults.extend(told);
    }

    fn tell(&self) {
        println!(
            "  {:<22} {:>5} frames, {:>4} with a shortened boom (nearest {:.2} m), moves {:.3} m \
             ({:.3} in the world) and turns {:.2} deg at most, {} moves forced, without a boom {} in rock, lowest {:.2} m over the ground, {} faults",
            self.view.name(),
            self.frames,
            self.shortened,
            self.least,
            self.most.0,
            self.steady,
            self.most.1,
            self.forced,
            self.bare,
            self.lowest,
            self.faults.len(),
        );
        for fault in [
            Fault::Solid,
            Fault::OutOfPicture,
            Fault::Moves,
            Fault::Turns,
            Fault::Low,
        ] {
            let of: Vec<_> = self.faults.iter().filter(|(is, ..)| *is == fault).collect();
            let Some(worst) = of.iter().max_by(|a, b| a.2.total_cmp(&b.2)) else {
                continue;
            };
            let at: Vec<i64> = of.iter().map(|(_, at, _)| *at as i64).collect();
            let (first, last) = (at.iter().min(), at.iter().max());
            println!(
                "      {fault:?}: {} frames between {first:?} and {last:?}, largest {:.3} at {:.1} m",
                of.len(),
                worst.2,
                worst.1
            );
        }
    }
}

/// Whether something solid is at the near plane of the camera, or between it and the car.
fn is_in_or_behind(
    shot: &Shot,
    body: &Pose,
    view: View,
    hits: &dyn Fn(Vec3, Vec3) -> bool,
) -> bool {
    let up = NEAR_PLANE * (shot.view.to_radians() / 2.0).tan();
    let corner =
        |x: f32, y: f32| shot.place + shot.turned * Vec3::new(x * up * WIDE, y * up, -NEAR_PLANE);
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, y)| corner(x, y));
    let is_in =
        (0..4).any(|at| hits(shot.place, corners[at]) || hits(corners[at], corners[(at + 1) % 4]));
    let on = |at: Vec3| body.position + body.rotation * at;
    let is_behind = match view.mount() {
        // An eye inside the box of the car.
        Mount::Body(_) => hits(on(Vec3::new(0.0, 0.6, 0.0)), shot.place),
        Mount::Rig(_) => hits(body.position + Vec3::Y * HUB, shot.place),
        // Along the flank: free to the tail lamp of its side or to the middle of the tail.
        Mount::Beside(eye) => {
            let side = (body.rotation.inverse() * (shot.place - body.position))
                .x
                .signum();
            let (wide, ..) = car::BODY;
            hits(on(Vec3::new(side * wide / 2.0, 0.7, 1.9)), shot.place)
                && hits(on(Vec3::new(0.0, 0.75, eye.at.z)), shot.place)
        }
    };
    is_in || is_behind
}

/// How far the car is out of the picture, as a part of half the picture: the corners of its
/// box, or for the view along the flank its rear wheel on that side.
fn out_of_picture(shot: &Shot, body: &Pose, view: View) -> f32 {
    let (wide, high, long, floor) = car::BODY;
    let points: Vec<Vec3> = match view {
        View::Near | View::Far | View::Front => (0..8)
            .map(|at| {
                let of = |bit: i32, low: f32, up: f32| if at >> bit & 1 == 0 { low } else { up };
                Vec3::new(
                    of(0, -wide / 2.0, wide / 2.0),
                    of(1, floor, high),
                    of(2, -car::NOSE, long - car::NOSE),
                )
            })
            .collect(),
        View::Low => {
            let side = (body.rotation.inverse() * (shot.place - body.position))
                .x
                .signum();
            let wheel = car::tune().wheels[if side > 0.0 { 3 } else { 2 }];
            let rim = |y: f32, z: f32| wheel.centre + Vec3::new(0.0, y, z) * wheel.radius;
            vec![rim(1.0, 0.0), rim(-1.0, 0.0), rim(0.0, 1.0), rim(0.0, -1.0)]
        }
        View::Bonnet | View::Bumper | View::Seat => Vec::new(),
    };
    let reach = (shot.view.to_radians() / 2.0).tan();
    let mut out = 0.0_f32;
    for point in points {
        let point = body.position + body.rotation * point;
        let seen = shot.turned.inverse() * (point - shot.place);
        if seen.z > -NEAR_PLANE {
            return f32::INFINITY;
        }
        let (x, y) = (seen.x / -seen.z / reach / WIDE, seen.y / -seen.z / reach);
        out = out.max(x.abs() - 1.0).max(y.abs() - 1.0);
    }
    out
}

fn watched() -> Vec<Watched> {
    View::ROUND.into_iter().map(Watched::new).collect()
}

/// Tells what was seen, and gives the number of faults.
fn told(name: &str, views: &[Watched]) -> usize {
    println!("{name}");
    views.iter().for_each(Watched::tell);
    views.iter().map(|view| view.faults.len()).sum()
}

/// Drives the whole route at a speed with every view looking.
fn drive(sim: &mut Sim, route: &Route, speed: f64) -> (Vec<Watched>, f64) {
    let mut views = watched();
    sim.app.world_mut().insert(sim.car, route.start);
    sim.place = None;
    for _ in 0..90 {
        sim.step(scraping::HELD);
    }
    let end = route.end - 40.0;
    let mut widest = 0.0_f64;
    for _ in 0..12_000 {
        sim.line = (route.lane, Some(speed));
        sim.step_with_autopilot();
        let station = sim.surveyed();
        let right = sim.place.map_or(0.0, |(_, right)| right);
        widest = widest.max((right - route.lane).abs());
        for view in &mut views {
            view.look(sim, station);
        }
        if station > end {
            return (views, widest);
        }
    }
    panic!(
        "the car did not come to the end, only to {:.0} m",
        sim.surveyed()
    );
}

#[test]
fn every_view_keeps_its_limits_on_the_whole_route() {
    let Some((route, solids)) = pack() else {
        return;
    };
    let mut faults = 0;
    for speed in [14.0, 25.0] {
        let mut sim = among(&route, &solids);
        let (views, widest) = drive(&mut sim, &route, speed);
        // Without its boom a camera is in the rock or behind it here: the test sees that.
        let bare: u32 = views.iter().map(|view| view.bare).sum();
        assert!(
            bare > 0,
            "nothing is in the way of any camera on this route"
        );
        let name = format!("{speed} m/s, at most {widest:.2} m from the middle of the lane");
        faults += told(&name, &views);
    }
    assert_eq!(faults, 0, "faults of the views, told above");
}

#[test]
fn every_view_keeps_its_limits_in_the_scrapes() {
    let Some((route, solids)) = pack() else {
        return;
    };
    let mut sim = among(&route, &solids);
    let mut faults = 0;
    for place in [(110.0, 1.0), (960.0, 1.0)] {
        // The slate cut and a retaining wall.
        for (degrees, speed) in [(8.0, 14.0), (8.0, 25.0), (20.0, 14.0), (45.0, 14.0)] {
            let mut views = watched();
            scrape_seen(&mut sim, &route, place, (degrees, speed), &mut |sim| {
                for view in &mut views {
                    view.look(sim, sim.surveyed());
                }
            });
            let name = format!("scrape at {place:?}, {degrees} degrees, {speed} m/s");
            faults += told(&name, &views);
        }
    }
    assert_eq!(faults, 0, "faults of the views, told above");
}
