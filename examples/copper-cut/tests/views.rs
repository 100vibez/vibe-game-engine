//! What every view must keep on a route: the camera is never in or behind something solid,
//! the car is in its picture, it neither jumps nor whirls, and it stays over the ground.
//!
//! A jump is a movement of the camera that neither following the car nor standing still
//! explains: more than [`MOVES`] in a frame in the axes of the car, and also in the axes of the
//! world with the travel of the car taken out. A wall that turns the car by 2 degrees in a frame
//! moves a camera that stands still 11 m behind it by 0.4 m in the axes of the car. The frames
//! over the limit in one of the two are told. So that the car does not leave a camera that
//! stands still, its whole box stays in the picture, and the direction to its middle turns by at
//! most [`TURNS`] in a frame, as the picture does.
//!
//! `COPPER_TRACE=<folder>` keeps what each view saw in the scrapes, to draw it: see `trace` of
//! the stills.
//!
//! These drives need a pack: `COPPER_ROUTE=<pack> cargo test --release -p copper-cut --test
//! views -- --ignored --nocapture`. Without one they are ignored.

mod offered;
mod scraping;

use copper_cut::boom::{Look, HUB};
use copper_cut::car;
use copper_cut::chase::{Chase, Seen, Shot};
use copper_cut::driving::Controls;
use copper_cut::route::Route;
use copper_cut::sim::Sim;
use copper_cut::views::{Mount, View};
use offered::{is_offered, judge_the_coming};
use scraping::{among, pack, scrape_seen};
use vibe_engine::core::Pose;
use vibe_engine::physics::{PhysicsWorld, QueryFilter};
use vibe_engine::prelude::*;

/// The limits, fixed before the first run. The place of the camera against the car moves at
/// most so far in a frame, in metres. Seen from the camera, neither the picture nor the middle
/// of the car turns by more than so far in a frame without a cut, in degrees.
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
    Swings,
    Low,
}

/// How far a view moved in a frame, in metres: in the axes of the car, and in those of the world
/// without the travel of the car. And the station.
#[derive(Debug, Clone, Copy, Default)]
struct Moved {
    in_the_car: f32,
    in_the_world: f32,
    station: f64,
}

/// What was seen of one view.
struct Watched {
    view: View,
    chase: Chase,
    before: Option<(Shot, Pose)>,
    frames: u32,
    shortened: u32,
    least: f32,
    /// The frame with the largest movement in the axes of the car, and the one in the world.
    worst: [Moved; 2],
    /// The frames over the limit only in the axes of the car, and only in the world.
    alone: [u32; 2],
    /// The most that the picture turned in a frame, in degrees.
    turned: f32,
    /// The most that the middle of the car turned in a frame as the camera sees it, in degrees.
    swung: f32,
    /// The frames with a shortened boom in which not all of the car is in the picture.
    cropped: u32,
    /// The most that the view from before the car rose over the nose, from 0 to 1.
    risen: f32,
    /// What it saw, a line for each frame.
    trace: String,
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
            worst: [Moved::default(); 2],
            alone: [0, 0],
            turned: 0.0,
            swung: 0.0,
            cropped: 0,
            risen: 0.0,
            trace: String::new(),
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
        let hits = |from: Vec3, to: Vec3| hit(sim, from, to).is_some();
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
        self.risen = self.risen.max(self.chase.rise.part());
        let is_short = self.chase.boom.short > SHORT;
        self.shortened += u32::from(is_short);
        self.least = self.least.min(shot.place.distance(body.position));
        let out = out_of_picture(&shot, &body, self.view);
        self.cropped += u32::from(is_short && out > 0.0);
        // The view along the flank is judged by its rear wheel, and only on a free way.
        if out > 0.0 && !(is_short && self.view == View::Low) {
            found.push((Fault::OutOfPicture, out));
        }
        let down = hit(sim, shot.place, shot.place + Vec3::NEG_Y * 30.0);
        let over = down.unwrap_or(30.0);
        self.lowest = self.lowest.min(over);
        if over < OVER_GROUND {
            found.push((Fault::Low, over));
        }
        if let Some((last, stood)) = self.before.filter(|_| !shot.is_cut) {
            found.extend(self.moved((&last, &stood), (&shot, &body), station));
        }
        self.trace += &line(&shot, &body);
        self.before = Some((shot, body));
        let told = found.into_iter().map(|(fault, by)| (fault, station, by));
        self.faults.extend(told);
    }

    /// What moved too far since the frame before.
    fn moved(
        &mut self,
        (last, stood): (&Shot, &Pose),
        (shot, body): (&Shot, &Pose),
        station: f64,
    ) -> Vec<(Fault, f32)> {
        let from_car = |shot: &Shot, body: &Pose| shot.place - body.position;
        let (now, before) = (from_car(shot, body), from_car(last, stood));
        let in_the_car = body.rotation.inverse() * now - stood.rotation.inverse() * before;
        let moved = Moved {
            in_the_car: in_the_car.length(),
            in_the_world: now.distance(before),
            station,
        };
        let both = [moved.in_the_car, moved.in_the_world];
        let worst = [self.worst[0].in_the_car, self.worst[1].in_the_world];
        for at in 0..2 {
            if both[at] > worst[at] {
                self.worst[at] = moved;
            }
            self.alone[at] += u32::from(both[at] > MOVES && both[1 - at] <= MOVES);
        }
        let mut found = Vec::new();
        let least = both[0].min(both[1]);
        if least > MOVES {
            found.push((Fault::Moves, least));
        }
        let turned = shot.turned.angle_between(last.turned).to_degrees();
        self.turned = self.turned.max(turned);
        if turned > TURNS {
            found.push((Fault::Turns, turned));
        }
        let swung = middle(shot, body).angle_between(middle(last, stood));
        let swung = swung.to_degrees();
        self.swung = self.swung.max(swung);
        if swung > TURNS {
            found.push((Fault::Swings, swung));
        }
        found
    }

    fn tell(&self) {
        println!(
            "  {:<22} {:>5} frames, {:>4} with a shortened boom (nearest {:.2} m, {} without the \
             whole car), without a boom {} in rock, lowest {:.2} m over the ground, {} faults",
            self.view.name(),
            self.frames,
            self.shortened,
            self.least,
            self.cropped,
            self.bare,
            self.lowest,
            self.faults.len(),
        );
        println!(
            "      turns {:.2} deg at most, the middle of the car {:.2} deg, risen by {:.2} at most",
            self.turned, self.swung, self.risen
        );
        for (name, worst, alone) in [
            ("of the car", self.worst[0], self.alone[0]),
            ("of the world", self.worst[1], self.alone[1]),
        ] {
            println!(
                "      most in the axes {name}: at {:.1} m, {:.3} m in the car and {:.3} m in the \
                 world; {alone} frames over the limit in these axes only",
                worst.station, worst.in_the_car, worst.in_the_world
            );
        }
        for fault in [
            Fault::Solid,
            Fault::OutOfPicture,
            Fault::Moves,
            Fault::Turns,
            Fault::Swings,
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

/// A frame of a view as numbers: the place and the turn of the car, those of the camera, and
/// its angle of view.
fn line(shot: &Shot, body: &Pose) -> String {
    let mut numbers = body.position.to_array().to_vec();
    numbers.extend(body.rotation.to_array());
    numbers.extend(shot.place.to_array());
    numbers.extend(shot.turned.to_array());
    numbers.push(shot.view);
    let numbers: Vec<String> = numbers.iter().map(ToString::to_string).collect();
    numbers.join(" ") + "\n"
}

/// The direction from the camera to the middle of the car, in the axes of the camera.
fn middle(shot: &Shot, body: &Pose) -> Vec3 {
    let (_, high, long, floor) = car::BODY;
    let middle = Vec3::new(0.0, f32::midpoint(floor, high), long / 2.0 - car::NOSE);
    let at = body.position + body.rotation * middle;
    shot.turned.inverse() * (at - shot.place)
}

/// How far something solid is on the way from a point to another, the car left out.
fn hit(sim: &Sim, from: Vec3, to: Vec3) -> Option<f32> {
    let world = sim.app.world().resource::<PhysicsWorld>();
    let filter = QueryFilter::new().excluding(sim.car).without_sensors();
    let way = to - from;
    let hit = world.ray_cast_filtered(from, way, way.length(), true, &filter)?;
    Some(hit.distance)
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
    let views = View::ROUND.into_iter().chain([View::COMING]);
    views.map(Watched::new).collect()
}

/// Tells what was seen, and gives the number of faults: of the views of the round, and of the
/// one that is coming.
fn told(name: &str, views: &[Watched]) -> (usize, usize) {
    println!("{name}");
    views.iter().for_each(Watched::tell);
    let of = |is_coming: bool| {
        let views = views
            .iter()
            .filter(|view| (view.view == View::COMING) == is_coming);
        views.map(|view| view.faults.len()).sum()
    };
    (of(false), of(true))
}

/// Runs without a pack too, so that no build offers the view where nobody counted its faults.
#[test]
fn no_key_and_no_setting_chooses_the_view_that_is_coming() {
    for view in View::ROUND {
        assert!(is_offered(view), "nothing chooses {view:?}");
    }
    assert!(!is_offered(View::COMING), "{:?} is offered", View::COMING);
}

/// One scrape with every view looking. It goes on for a second more than a scrape is measured,
/// four in all.
fn scraped(sim: &mut Sim, route: &Route, place: (f64, f32), way: (f32, f32)) -> Vec<Watched> {
    let mut views = watched();
    let mut look = |sim: &Sim| {
        let station = sim.surveyed();
        for view in &mut views {
            view.look(sim, station);
        }
    };
    scrape_seen(sim, route, place, way, &mut look);
    for _ in 0..60 {
        sim.step(Controls::default());
        look(sim);
    }
    views
}

/// Writes what each view saw, if `COPPER_TRACE` names a folder.
fn keep(name: &str, views: &[Watched]) {
    let Some(folder) = std::env::var_os("COPPER_TRACE") else {
        return;
    };
    for view in views {
        let file = format!("{name}-view-{}.txt", view.view.number() + 1);
        let to = std::path::Path::new(&folder).join(file);
        std::fs::write(to, &view.trace).expect("the trace is written");
    }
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
#[ignore = "needs the pack of Fern Weir, which is not in the repository: COPPER_ROUTE=<pack>"]
fn every_view_keeps_its_limits_on_the_whole_route() {
    let (route, solids) = pack();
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
        // On the route the view that is coming keeps the limits too.
        let (of_the_round, of_the_coming) = told(&name, &views);
        faults += of_the_round + of_the_coming;
    }
    assert_eq!(faults, 0, "faults of the views, told above");
}

#[test]
#[ignore = "needs the pack of Fern Weir, which is not in the repository: COPPER_ROUTE=<pack>"]
fn every_view_keeps_its_limits_in_the_scrapes() {
    let (route, solids) = pack();
    let mut sim = among(&route, &solids);
    let (mut faults, mut of_the_coming) = (0, 0);
    for place in [(110.0, 1.0), (960.0, 1.0)] {
        // The slate cut and a retaining wall.
        for (degrees, speed) in [(8.0, 14.0), (8.0, 25.0), (20.0, 14.0), (45.0, 14.0)] {
            let views = scraped(&mut sim, &route, place, (degrees, speed));
            keep(&format!("{}-{degrees}-{speed}", place.0), &views);
            let name = format!("scrape at {place:?}, {degrees} degrees, {speed} m/s");
            let told = told(&name, &views);
            faults += told.0;
            of_the_coming += told.1;
        }
    }
    assert_eq!(faults, 0, "faults of the views, told above");
    judge_the_coming(of_the_coming);
}
