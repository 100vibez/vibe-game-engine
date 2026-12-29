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
//! `... --bin stills -- <folder> pad-front pad-left pad-rear pad-seat` writes the car alone on
//! a level pad instead, for the look sheet of the car: see `pad.rs`.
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
#[path = "stills/pad.rs"]
mod pad;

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
            let lens = Camera::perspective(eye.view, 0.1, 4000.0);
            draw(&mut renderer, car, chase::stands(check), &eye, lens, &to)?;
        }
    }
    for (name, ahead) in QUARTERS {
        if asked.iter().any(|asked| asked == name) {
            scenery::show_view(renderer.world_mut(), CarView::Outside);
            look::expose(renderer.world_mut(), false);
            let stands = chase::stands(&CHECKS[1]);
            let (to, eye) = (Path::new(&folder).join(name), quarter(&stands, ahead));
            let lens = Camera::perspective(eye.view, 0.1, 4000.0);
            draw(&mut renderer, car, stands, &eye, lens, &to)?;
        }
    }
    Ok(())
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
    let nose = car.forward();
    let place = car.position - nose * 5.7 + Vec3::Y * 1.72;
    let turned = chase::looking(place, car.position + nose * 18.0 + Vec3::Y, 0.0);
    (place, turned)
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
