//! Pictures of another route: `... --bin stills -- <folder> route [stations]`.
//!
//! The car stands at each station in the right lane, every 120 m if none is named. It is drawn
//! from the seat and from outside. `size` draws it at the first station from behind, from the
//! side and from straight above, to compare it with the width of the road. The eye at its side is
//! 8 m to the right, so a station with nothing there shows it best, such as one beside water.
//!
//! `views` draws the car at each station from every view of the game, `<station>-<key>.png`,
//! with the boom as the solid things of the pack leave it. The car stands there on its wheels.
//!
//! `route-drive` drives the whole route by itself, says how, and then draws that drive from both
//! views at the level of `COPPER_LEVEL` and says what its frames cost.

use std::path::Path;
use std::time::Instant;

use copper_cut::autopilot::pace_to;
use copper_cut::boom::{Look, NEAR};
use copper_cut::chase::{self, Chase, Eye, Seen, SEAT, SEAT_DOWN};
use copper_cut::collision::Solids;
use copper_cut::driving::Controls;
use copper_cut::proof::Drive;
use copper_cut::route::{self, Route};
use copper_cut::scenery::{self, CarView, Kits};
use copper_cut::shown::shadow_of;
use copper_cut::sim::Sim;
use copper_cut::views::View;
use copper_cut::{collision, look};
use vibe_engine::core::Pose;
use vibe_engine::ecs::Entity;
use vibe_engine::physics::PhysicsWorld;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;

use super::film::Drives;

/// How far apart the pictures are when no station is named, in metres.
const APART: usize = 120;
/// The eye straight above: how high it is, and how much of the road its picture shows from top
/// to bottom, in metres. From so high the roof of the car looks only 3% larger than it is.
const ABOVE: (f32, f32) = (40.0, 12.0);
/// What is higher than this over the road is not drawn from above, in metres: the crowns of the
/// trees would hide the car.
const CUT: f32 = 4.0;

/// Whether these pictures are asked for.
pub fn is_asked(name: &str) -> bool {
    matches!(
        name,
        "route"
            | "size"
            | "route-drive"
            | "views"
            | "cost"
            | "film"
            | "times"
            | "swing"
            | "keys"
            | "hand"
    )
}

/// Draws the pictures that are `asked` for into `folder`.
pub fn draw(kits: &Kits, size: (u32, u32), folder: &str, asked: &[String]) -> Result<(), String> {
    let pack = route::folder().ok_or("COPPER_ROUTE names no folder")?;
    let route = route::read(&pack)?;
    if asked.iter().any(|name| name == "hand") {
        return super::hand::drive(&route, Path::new(folder));
    }
    let start = Instant::now();
    let (mut renderer, car) = super::scene(kits, size)?;
    println!("{}, {} x {}", renderer.gpu(), size.0, size.1);
    renderer.run(1)?;
    println!("read in {:.1} s", start.elapsed().as_secs_f32());
    if asked.iter().any(|name| name == "route-drive") {
        return drive(&mut renderer, car, &route, &pack);
    }
    let mut stations: Vec<f64> = asked.iter().filter_map(|name| name.parse().ok()).collect();
    if stations.is_empty() {
        let last = route.end as usize;
        stations = (0..last).step_by(APART).map(|at| at as f64).collect();
    }
    let folder = Path::new(folder);
    if asked.iter().any(|name| name == "size") {
        let at = stations.first().copied().unwrap_or(0.0);
        return draw_size(&mut renderer, car, &route.recovery(at), folder);
    }
    let asks = |name: &str| asked.iter().any(|asked| asked == name);
    if ["film", "swing", "keys", "times"].into_iter().any(asks) {
        let to = (folder, !asks("times"), who_drives(asked, &stations));
        let views = chosen_views(asked);
        return super::film::draw(&mut renderer, car, (&route, &pack), &views, to);
    }
    if asks("views") {
        let what = (&stations[..], &chosen_views(asked)[..]);
        return draw_views(&mut renderer, car, (&route, &pack), what, folder);
    }
    let is_cost = asked.iter().any(|name| name == "cost");
    for at in stations {
        if is_cost {
            cost(&mut renderer, car, &route.recovery(at), at)?;
        } else {
            draw_place(&mut renderer, car, &route, at, folder)?;
        }
    }
    Ok(())
}

/// The views that are named, or all of them.
fn chosen_views(asked: &[String]) -> Vec<View> {
    let named = |view: &View| asked.contains(&format!("view-{}", view.number() + 1));
    let mut views: Vec<View> = View::ROUND.into_iter().chain([View::COMING]).collect();
    if views.iter().any(named) {
        views.retain(named);
    }
    views
}

/// Who drives the film that is asked for.
fn who_drives(asked: &[String], stations: &[f64]) -> Drives {
    let asks = |name: &str| asked.iter().any(|asked| asked == name);
    match stations.first() {
        _ if asks("keys") => Drives::Keys,
        Some(&from) if asks("swing") => Drives::Swing(from),
        _ => Drives::Itself,
    }
}

/// What a frame costs from the seat while the car stands at a station.
fn cost(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    stands: &Transform,
    at: f64,
) -> Result<(), String> {
    show(renderer, View::Seat);
    let mut settled = *stands;
    settled.position -= stands.up() * super::PUT_AT;
    put(renderer, car, &settled, (&seat_of(&settled), true));
    super::cost::tell(renderer, &format!("seat {at:.0}"))
}

/// The car at a station, from the seat and from outside.
fn draw_place(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    route: &Route,
    at: f64,
    folder: &Path,
) -> Result<(), String> {
    let stands = route.recovery(at);
    for (view, name, eye) in [
        (CarView::Seat, "seat", seat(&stands)),
        (
            CarView::Outside,
            "outside",
            outside(&stands, route, at, 0.0),
        ),
    ] {
        scenery::show_view(renderer.world_mut(), view);
        look::expose(renderer.world_mut(), view == CarView::Seat);
        let lens = chase::lens(eye.view, view == CarView::Seat);
        let to = folder.join(format!("{name}-{at:04.0}"));
        super::draw(renderer, car, stands, &eye, lens, &to)?;
    }
    Ok(())
}

/// The car on its wheels at each station, from these views.
fn draw_views(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    (route, pack): (&Route, &Path),
    (stations, views): (&[f64], &[View]),
    folder: &Path,
) -> Result<(), String> {
    let solids = collision::read(&collision::folder_of(pack))?;
    for &station in stations {
        let sim = settled(&solids, route.recovery(station));
        let stands = sim.transform();
        let seen = Seen {
            entity: sim.car,
            body: Pose::of(&stands),
            velocity: Vec3::ZERO,
            station: Some(route.course.at(station)),
            seat: None,
        };
        let world = sim.app.world().resource::<PhysicsWorld>();
        for &view in views {
            let mut chase = Chase::default();
            chase.choose(view);
            let shot = chase.shot(&seen, (&route.course, world), 1.0 / 60.0);
            let eye = Eye {
                place: shot.place,
                aim: shot.place + shot.turned * Vec3::NEG_Z,
                view: shot.view,
                roll: 0.0,
            };
            show(renderer, view);
            let to = folder.join(format!("{station:04.0}-{}", view.number() + 1));
            let lens = chase::lens(eye.view, view == View::Seat);
            // The picture takes the car down again by what a car is put over the road.
            let mut put = stands;
            put.position += put.up() * super::PUT_AT;
            super::draw(renderer, car, put, &eye, lens, &to)?;
            println!(
                "  {}, boom shorter by {:.2} m",
                view.name(),
                chase.boom.short
            );
            let looks = (eye.aim - eye.place).normalize();
            println!(
                "  eye {:.4}, looks along {looks:.5}, {:.3} degrees from top to bottom",
                eye.place, eye.view
            );
        }
    }
    Ok(())
}

/// A car that stands on its wheels at a place. No pedal is held: a brake that is held is the
/// reverse once the car stands. On the steepest part it rolls by a hand in this time.
fn settled(solids: &Solids, place: Transform) -> Sim {
    let mut sim = Sim::on_solids(solids, place);
    for _ in 0..STANDS {
        sim.step(Controls::default());
    }
    sim
}

/// Shows what a view shows of the car, with its exposure. Of the body that a view leaves out the
/// shadow stays.
pub(super) fn show(renderer: &mut HeadlessRenderer, view: View) {
    let is_seat = view == View::Seat;
    let part = if is_seat {
        CarView::Seat
    } else {
        CarView::Outside
    };
    let is_seen = view.shows_the_body();
    let world = renderer.world_mut();
    scenery::show_view(world, part);
    look::expose(world, is_seat);
    for (part, mut mesh) in world.query::<(&CarView, &mut Mesh)>().iter_mut(world) {
        mesh.shadow = shadow_of(*part, is_seen);
    }
}

/// The car from behind, from its side, and from straight above.
fn draw_size(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    stands: &Transform,
    folder: &Path,
) -> Result<(), String> {
    scenery::show_view(renderer.world_mut(), CarView::Outside);
    look::expose(renderer.world_mut(), false);
    let (high, shown) = ABOVE;
    let middle = stands.position + Vec3::Y * 0.6;
    let eye = |place: Vec3, view: f32| Eye {
        place,
        aim: middle,
        view,
        roll: 0.0,
    };
    let above = Eye {
        place: stands.position + Vec3::Y * high,
        // A little ahead, so that the way of the road is up in the picture.
        aim: stands.position + stands.forward() * 0.02,
        view: 2.0 * (shown / 2.0 / high).atan().to_degrees(),
        roll: 0.0,
    };
    for (name, eye, near) in [
        (
            "size-behind",
            eye(middle - stands.forward() * 11.0 + Vec3::Y * 1.0, 40.0),
            0.1,
        ),
        (
            "size-side",
            eye(middle + stands.right() * 8.0 + Vec3::Y * 0.8, 40.0),
            0.1,
        ),
        ("size-above", above, high - CUT),
    ] {
        let lens = Camera::perspective(eye.view, near, 4000.0);
        super::draw(renderer, car, *stands, &eye, lens, &folder.join(name))?;
    }
    Ok(())
}

/// The eye of the driver of a car that is put on the road and has not settled yet.
fn seat(car: &Transform) -> Eye {
    let mut settled = *car;
    settled.position -= car.up() * super::PUT_AT;
    seat_of(&settled)
}

/// The eye of the driver of a car on its wheels.
fn seat_of(car: &Transform) -> Eye {
    let place = car.position + car.rotation * SEAT.0;
    let down = Quat::from_rotation_x(-SEAT_DOWN.to_radians());
    Eye {
        place,
        aim: place + car.rotation * down * Vec3::NEG_Z,
        view: SEAT.1,
        roll: 0.0,
    }
}

/// The eye behind a car at a station of the route, at a speed in m/s, on a free way.
fn outside(car: &Transform, route: &Route, at: f64, speed: f32) -> Eye {
    let reach = NEAR.at(speed);
    let rises = chase::rises(&route.course, route.course.at(at), &reach);
    let nose = car.forward().with_y(0.0).normalize_or(Vec3::NEG_Z);
    let (eye, aim) = reach.boom(nose, rises, &Look::default());
    Eye {
        place: car.position + eye,
        aim: car.position + aim,
        view: reach.view,
        roll: 0.0,
    }
}

/// The car in a step of the drive.
pub(super) struct Step {
    station: f64,
    body: Transform,
    /// Its speed along its nose, in m/s.
    speed: f32,
    /// How far it is from the middle of its lane, in metres.
    aside: f64,
    /// Whether a wheel carries nothing.
    in_the_air: bool,
}

/// The steps in which the car comes down on its wheels for a still: half a second.
const STANDS: u32 = 30;
/// The steps in which the car settles on its wheels before it drives off: two seconds.
const SETTLES: u32 = 120;
/// The most steps of a drive: five minutes, more than twice what one takes.
pub(super) const MOST: u32 = 18_000;

/// The car at rest at the start of the route, on the solid things of the pack.
pub(super) fn at_the_start(route: &Route, pack: &Path) -> Result<Sim, String> {
    let solids = collision::read(&collision::folder_of(pack))?;
    let mut sim = Sim::on_solids(&solids, route.start);
    sim.course = Some(route.course.clone());
    sim.line = (route.lane, Some(0.0));
    for _ in 0..SETTLES {
        sim.step_with_autopilot();
    }
    Ok(sim)
}

/// Drives the route from its start until the car rests at its end, on the solid things of the
/// pack. After each step `each` sees where everything is.
pub(super) fn driven(
    route: &Route,
    pack: &Path,
    mut each: impl FnMut(&Sim),
) -> Result<Vec<Step>, String> {
    let mut sim = at_the_start(route, pack)?;
    let mut steps = Vec::new();
    for _ in 0..MOST {
        sim.line.1 = Some(pace_to(route.end, sim.surveyed()));
        sim.step_with_autopilot();
        let (station, speed) = (sim.surveyed(), sim.speed());
        if !sim.is_over_ground() {
            return Err(format!("no ground under the car at {station:.0} m"));
        }
        each(&sim);
        let right = sim.place.map_or(route.lane, |(_, right)| right);
        steps.push(Step {
            station,
            body: sim.transform(),
            speed,
            aside: (right - route.lane).abs(),
            in_the_air: sim.loads().iter().any(|load| *load <= 0.0),
        });
        if station > route.end - 30.0 && speed.abs() < 0.05 {
            return Ok(steps);
        }
    }
    let last = steps.last().map_or(0.0, |step| step.station);
    Err(format!(
        "the car did not come to the end, only to {last:.0} m"
    ))
}

/// Says what a person wants to know of a drive.
fn tell(steps: &[Step], end: f64) {
    let fastest = steps.iter().map(|step| step.speed).fold(0.0, f32::max);
    let last = steps.last().map_or(0.0, |step| step.station);
    let widest = steps.iter().max_by(|a, b| a.aside.total_cmp(&b.aside));
    let (aside, at) = widest.map_or((0.0, 0.0), |step| (step.aside, step.station));
    println!(
        "driven to {last:.1} m of {end:.0} in {:.1} s, at most {:.0} km/h, at most {aside:.2} m \
         from the middle of the lane (at {at:.0} m), {} steps with a wheel in the air",
        steps.len() as f32 / 60.0,
        fastest * 3.6,
        steps.iter().filter(|step| step.in_the_air).count(),
    );
}

/// Draws the whole drive from the seat and from outside at the level that `COPPER_LEVEL` names,
/// and says what its frames cost. The physics has run before and is not in these times.
///
/// Each frame is waited for until the GPU has done it, so that a slow one has its place on the
/// road. In a game the processor and the GPU work at the same time, and a frame takes less: on an
/// Apple M5 12.6 ms where this says 21.6. Compare these times with each other only.
/// `COPPER_TIMES=<file>` keeps the time of every frame with its station.
fn drive(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    route: &Route,
    pack: &Path,
) -> Result<(), String> {
    let steps = driven(route, pack, |_| ())?;
    tell(&steps, route.end);
    renderer.set_frame_seconds(super::EVERY as f32 / 60.0);
    let mut every = String::from("view,station,ms\n");
    for view in [CarView::Seat, CarView::Outside] {
        scenery::show_view(renderer.world_mut(), view);
        look::expose(renderer.world_mut(), view == CarView::Seat);
        let mut frames = Drive::default();
        for (number, step) in steps.iter().step_by(super::EVERY).enumerate() {
            let eye = match view {
                CarView::Seat => seat_of(&step.body),
                CarView::Outside => outside(&step.body, route, step.station, step.speed),
            };
            put(renderer, car, &step.body, (&eye, view == CarView::Seat));
            if number == 0 {
                // The first picture of a view waits for what it needs.
                renderer.run(super::BEFORE)?;
            }
            let start = Instant::now();
            renderer.run(1)?;
            let took = start.elapsed();
            frames.add(took, step.station);
            let ms = took.as_secs_f64() * 1000.0;
            every += &format!("{view:?},{:.2},{ms:.3}\n", step.station);
        }
        println!(
            "{}",
            frames.report(&format!("{:?}, {view:?}, each waited for", look::level()))
        );
    }
    if let Some(file) = std::env::var_os("COPPER_TIMES") {
        std::fs::write(file, every).map_err(|error| error.to_string())?;
    }
    Ok(())
}

/// Puts the models of the car where its body is, and the camera at the eye, which is in the
/// seat or not.
fn put(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    body: &Transform,
    (eye, seated): (&Eye, bool),
) {
    let world = renderer.world_mut();
    if let Some(mut place) = world.get_mut::<Transform>(car) {
        *place = super::model(body);
    }
    for mut camera in world.query::<&mut Camera>().iter_mut(world) {
        *camera = chase::lens(eye.view, seated);
    }
    renderer.move_camera(eye.place, chase::looking(eye.place, eye.aim, 0.0));
}
