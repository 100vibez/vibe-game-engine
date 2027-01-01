//! Draws the road from the fixed eyes of the design, without a window, and says what a
//! frame costs.
//!
//! `cargo run --release -p copper-cut --bin stills -- <folder> [A B C]` writes one picture
//! for each eye to the folder. The eyes and the places of the car are those of the game
//! (`chase::CHECKS`), so its own pictures show the same.
//!
//! `... --bin stills -- <folder> front-quarter rear-quarter` writes the car from near by, from
//! a front and a rear corner on its side in the sun, where it stands beside the grate.
//!
//! `... --bin stills -- <folder> behind-rest behind-30 behind-bend far-rest far-30 far-bend`
//! writes what the camera behind the car shows: the rig of the drive at rest, at 30 m/s and
//! in a bend, and the far rig at the same three.
//!
//! `... --bin stills -- <folder> pad-front pad-left pad-rear pad-seat` writes the car alone on
//! a level pad instead, for the look sheet of the car: see `pad.rs`.
//!
//! With `COPPER_ROUTE`, `... --bin stills -- <folder> route` or `size` draws the car on that
//! route: see `route.rs`. `film` and `times` draw the whole drive of it, `swing` a hand
//! that holds the car into a wall: see `film.rs`.
//!
//! `COPPER_SIZE=1256x680` gives the pictures another size.
//!
//! `COPPER_LOCK=24` turns the front wheels so many degrees to the left, and the steering wheel
//! with them; a number below zero turns them to the right.
//!
//! `... --bin stills -- drive` draws the first 420 m instead, as the driver of the proof run
//! drives them: from the seat and from behind, at the medium and the high level. It says how
//! long the frames took and where the slowest was. Nothing is written.

use std::f32::consts::PI;
use std::path::Path;
use std::time::Instant;

use copper_cut::boom::{Look, FAR, NEAR};
use copper_cut::chase::{self, Eye, CHECKS};
use copper_cut::proof::Drive;
use copper_cut::scenery::{self, CarPose, CarView, Kits};
use copper_cut::shown::STEERING_WHEEL;
use copper_cut::sim::Sim;
use copper_cut::{look, road};
use vibe_engine::ecs::Entity;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::QualityTier;

// Beside this file a module would be taken for a program of its own.
#[path = "stills/cost.rs"]
mod cost;
#[path = "stills/film.rs"]
mod film;
#[path = "stills/pad.rs"]
mod pad;
#[path = "stills/route.rs"]
mod route;
#[path = "stills/trace.rs"]
mod trace;

/// The size of a picture, when `COPPER_SIZE` does not give another.
const SIZE: (u32, u32) = (1920, 1080);
/// How high over the road a car is put, in metres. At rest it stands on the road.
pub(crate) const PUT_AT: f32 = 0.08;
/// The frames before a picture is kept, for what gathers over several frames.
const BEFORE: u32 = 90;
/// The frames that are timed.
const TIMED: u32 = 120;
/// The pictures of the car from near by: the name, and how far before the middle of the car
/// the eye is, in metres. It is 3.4 m beside the car and 1.25 m over the road.
const QUARTERS: [(&str, f32); 2] = [("front-quarter", 4.2), ("rear-quarter", -4.4)];
/// The pictures from the camera behind the car: the name, the station of the survey at
/// which the car stands, the speed that the rig is drawn for in m/s, and whether it is the
/// far rig. At 40 m and 70 m the road is straight, at 118 m it bends.
const BEHIND: [(&str, f64, f32, bool); 6] = [
    ("behind-rest", 40.0, 0.0, false),
    ("behind-30", 70.0, 30.0, false),
    ("behind-bend", 118.0, 14.0, false),
    ("far-rest", 40.0, 0.0, true),
    ("far-30", 70.0, 30.0, true),
    ("far-bend", 118.0, 14.0, true),
];

fn main() -> Result<(), String> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let mut asked = std::env::args().skip(1);
    let folder = asked.next().ok_or("name a folder for the pictures")?;
    let asked: Vec<String> = asked.collect();
    let kits = Kits::find().ok_or("there is no folder of kits: see unpack-kits.py")?;
    let size = size();
    if asked.iter().any(|name| pad::is_asked(name)) {
        return pad::draw(&kits, size, &folder, &asked);
    }
    if asked.first().is_some_and(|name| name == "trace") {
        return trace::draw(&kits, size, &folder, &asked[1..]);
    }
    if asked.iter().any(|name| route::is_asked(name)) {
        return route::draw(&kits, size, &folder, &asked);
    }
    let (mut renderer, car) = scene(&kits, size)?;
    println!("{}, {} x {}", renderer.gpu(), size.0, size.1);
    if let Some(steer) = lock() {
        let pose = CarPose {
            steer,
            steering_wheel: steer * STEERING_WHEEL,
            ..CarPose::default()
        };
        scenery::pose_at_once(renderer.world_mut(), car, pose);
    }
    if folder == "drive" {
        return drive(&mut renderer, car);
    }
    for check in &CHECKS {
        if asked.is_empty() || asked.iter().any(|name| name == check.name) {
            let view = if check.from_the_seat {
                CarView::Seat
            } else {
                CarView::Outside
            };
            scenery::show_view(renderer.world_mut(), view);
            look::expose(renderer.world_mut(), check.from_the_seat);
            let (to, eye) = (Path::new(&folder).join(check.name), check.eye());
            let lens = chase::lens(eye.view, check.from_the_seat);
            draw(&mut renderer, car, chase::stands(check), &eye, lens, &to)?;
        }
    }
    from_outside(&mut renderer, car, &folder, &asked)
}

/// The pictures of the car from near by and from the camera behind it that are asked for.
fn from_outside(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    folder: &str,
    asked: &[String],
) -> Result<(), String> {
    let quarters = QUARTERS.map(|(name, ahead)| {
        let stands = chase::stands(&CHECKS[1]);
        (name, stands, quarter(&stands, ahead))
    });
    let behind = BEHIND.map(|(name, station, speed, far)| {
        let stands = road::recovery(station);
        (name, stands, self::behind(&stands, station, speed, far))
    });
    for (name, stands, eye) in quarters.into_iter().chain(behind) {
        if asked.iter().any(|asked| asked == name) {
            scenery::show_view(renderer.world_mut(), CarView::Outside);
            look::expose(renderer.world_mut(), false);
            let lens = Camera::perspective(eye.view, 0.1, 4000.0);
            draw(
                renderer,
                car,
                stands,
                &eye,
                lens,
                &Path::new(folder).join(name),
            )?;
        }
    }
    Ok(())
}

/// The eye of the camera behind a car that goes steadily along its nose at a speed, at a
/// station of the survey: the rig of the drive, or the far one.
fn behind(car: &Transform, station: f64, speed: f32, far: bool) -> Eye {
    let course = road::Course::first_drive();
    let reach = if far { FAR } else { NEAR }.at(speed);
    let rises = chase::rises(&course, course.at(station), &reach);
    let nose = car.forward();
    let level = Vec3::new(nose.x, 0.0, nose.z).normalize();
    let (place, aim) = reach.boom(level, rises, &Look::default());
    let datum = car.position - Vec3::Y * PUT_AT;
    Eye {
        place: datum + place,
        aim: datum + aim,
        view: reach.view,
        roll: 0.0,
    }
}

/// An eye at a corner of the car, on its side in the sun, that looks at the whole car.
fn quarter(car: &Transform, ahead: f32) -> Eye {
    let side = car.right() * car.right().dot(look::towards_sun()).signum();
    Eye {
        place: car.position + car.forward() * ahead + side * 3.4 + car.up() * 1.25,
        aim: car.position + car.forward() * ahead.signum() * 0.2 + car.up() * 0.55,
        view: 30.0,
        roll: 0.0,
    }
}

/// The turn of the front wheels that `COPPER_LOCK` asks for, in radians.
fn lock() -> Option<f32> {
    let asked = std::env::var("COPPER_LOCK").ok()?;
    Some(asked.parse::<f32>().ok()?.to_radians())
}

/// The size of the pictures.
fn size() -> (u32, u32) {
    let asked = std::env::var("COPPER_SIZE").ok();
    let sides = asked.as_deref().and_then(|text| text.split_once('x'));
    let sides = sides.and_then(|(wide, high)| Some((wide.parse().ok()?, high.parse().ok()?)));
    sides.unwrap_or(SIZE)
}

/// The road with its scenery and the car, ready to be drawn.
fn scene(kits: &Kits, size: (u32, u32)) -> Result<(HeadlessRenderer, Entity), String> {
    let mut scene = SceneDocument::new("Stills");
    scene.spawn_camera().build();
    look::dress(&mut scene);
    let mut renderer = HeadlessRenderer::new(scene, look::render_config(), size.0, size.1)?;
    let world = renderer.world_mut();
    world.insert_resource(kits.root());
    scenery::place(world, scenery::pieces(kits)?);
    scenery::place_lamp(world, kits)?;
    let car = scenery::place_car(world, kits)?;
    look::light_tail_lamps(world, car);
    Ok((renderer, car))
}

/// Where the models of the car are for a place of its body. They have their nose along +Z,
/// and the body along -Z.
fn model(body: &Transform) -> Transform {
    Transform::from_position(body.position).with_rotation(body.rotation * Quat::from_rotation_y(PI))
}

/// The drive ends here, in metres of the survey.
const END: f64 = 415.0;
/// One of so many steps of the drive is drawn.
const EVERY: usize = 2;

/// The places of the car in the proof run, with their stations: a row for each drawn step.
fn places() -> Vec<(f64, Transform)> {
    let mut sim = Sim::on_road(road::START);
    let mut places = Vec::new();
    // A minute is twice what the drive takes.
    for step in 0..3600 {
        sim.step_with_autopilot();
        if step % EVERY == 0 {
            places.push((sim.surveyed(), sim.transform()));
        }
        if sim.surveyed() > END {
            break;
        }
    }
    places
}

/// Where the camera is and how it is turned, near enough to that of the game to cost the same.
fn camera(car: &Transform, view: CarView) -> (Vec3, Quat) {
    let check = &CHECKS[2];
    let seated = chase::stands(check);
    if view == CarView::Seat {
        let seat = seated.rotation.inverse() * (check.eye().place - seated.position);
        return (car.position + car.rotation * seat, car.rotation);
    }
    let (nose, reach) = (car.forward(), NEAR.at(0.0));
    let place = car.position - nose * reach.back + Vec3::Y * reach.up;
    let aim = car.position + nose * reach.ahead + Vec3::Y * reach.aim;
    (place, chase::looking(place, aim, 0.0))
}

/// Draws the whole drive in both views at both levels, and says what its frames cost.
fn drive(renderer: &mut HeadlessRenderer, car: Entity) -> Result<(), String> {
    let places = places();
    let world = renderer.world_mut();
    let mut cameras = world.query::<&mut Camera>();
    for mut camera in cameras.iter_mut(world) {
        *camera = Camera::perspective(58.0, 0.1, 4000.0);
    }
    for level in [QualityTier::Medium, QualityTier::High] {
        renderer.set_config(look::render_config_at(level));
        for view in [CarView::Seat, CarView::Outside] {
            let frames = drive_once(renderer, car, &places, view)?;
            println!("{}", frames.report(&format!("{level:?}, {view:?}")));
        }
    }
    Ok(())
}

/// Draws the drive in one view.
fn drive_once(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    places: &[(f64, Transform)],
    view: CarView,
) -> Result<Drive, String> {
    scenery::show_view(renderer.world_mut(), view);
    // The first picture of a drive waits for what a new view needs.
    if let Some((_, body)) = places.first() {
        put(renderer, car, body, view);
        renderer.run(BEFORE)?;
    }
    let mut frames = Drive::default();
    for (station, body) in places {
        put(renderer, car, body, view);
        let start = Instant::now();
        renderer.run(1)?;
        frames.add(start.elapsed(), *station);
    }
    Ok(frames)
}

/// Puts the car somewhere and the camera where the view has it.
fn put(renderer: &mut HeadlessRenderer, car: Entity, body: &Transform, view: CarView) {
    if let Some(mut place) = renderer.world_mut().get_mut::<Transform>(car) {
        *place = model(body);
    }
    let (place, turned) = camera(body, view);
    renderer.move_camera(place, turned);
}

/// Draws the picture of one eye through a lens, with the car where it `stands`, and prints
/// what its frame costs.
pub(crate) fn draw(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    mut stands: Transform,
    eye: &Eye,
    lens: Camera,
    to: &Path,
) -> Result<(), String> {
    let world = renderer.world_mut();
    if let Some(mut place) = world.get_mut::<Transform>(car) {
        stands.position -= stands.up() * PUT_AT;
        *place = model(&stands);
    }
    let mut cameras = world.query::<&mut Camera>();
    for mut camera in cameras.iter_mut(world) {
        *camera = lens.clone();
    }
    let turned = chase::looking(eye.place, eye.aim, eye.roll.to_radians());
    renderer.move_camera(eye.place, turned);
    let file = to.with_extension("png");
    let picture = renderer.render(BEFORE)?;
    picture.save(&file).map_err(|error| error.to_string())?;
    series(renderer, &to.with_extension("series"))?;
    let start = Instant::now();
    renderer.run(TIMED)?;
    let frame = start.elapsed().as_secs_f64() * 1000.0 / f64::from(TIMED);
    let counts = renderer.frame_counts();
    println!(
        "{}: {frame:.2} ms a frame, {} draws, {} triangles",
        file.display(),
        counts.draw_calls,
        counts.triangles
    );
    // What each pass costs, on request: this slows the frames down that it measures.
    if std::env::var_os("COPPER_PASSES").is_some() {
        for pass in renderer.measure_passes()? {
            println!("  {pass:?}");
        }
    }
    Ok(())
}

/// Local only: STILL_SERIES="x y wide high frames" writes the light of a part of the next frames, as
/// 32-bit floats, red green blue.
fn series(renderer: &mut HeadlessRenderer, to: &Path) -> Result<(), String> {
    let Ok(asked) = std::env::var("STILL_SERIES") else {
        return Ok(());
    };
    let of: Vec<u32> = asked.split(' ').filter_map(|n| n.parse().ok()).collect();
    let [x, y, wide, high, frames] = of[..] else {
        return Err("STILL_SERIES has five numbers".to_owned());
    };
    let mut bytes = Vec::new();
    for _ in 0..frames {
        let picture = renderer.render_hdr(1)?;
        for row in y..y + high {
            for column in x..x + wide {
                let pixel = picture.get_pixel(column, row);
                for part in 0..3 {
                    bytes.extend_from_slice(&pixel[part].to_le_bytes());
                }
            }
        }
    }
    std::fs::write(to, bytes).map_err(|error| error.to_string())
}
