//! The whole route as a film, without a window: `... --bin stills -- <folder> film view-2`.
//!
//! The own driver of the game drives the route first, on the solid things of the pack, and the
//! cameras of the views follow it as in the game. Then every sixtieth of a second is drawn, so
//! that what gathers over several frames gathers as in a game, and every second picture goes to
//! `ffmpeg`: `<folder>/view-2.mp4` has 30 pictures a second. `view-2.csv` has the station of each.
//!
//! `... -- <folder> times view-2` draws the same frames and keeps no picture, since the film takes
//! a part of the processor for itself. `<folder>/times-2.csv` has for each frame its station, its
//! time, the sums of the steps and passes on the processor and on the card, draws and triangles.
//! Each frame is waited for, so it takes longer than in a game: compare these times with each
//! other only.
//!
//! `... -- <folder> swing 318 view-2` is a film of what a hand does that holds the car into the
//! wall on the right: the own driver up to that station, then the throttle and the steering
//! held ([`HELD`]). It begins a second before that place.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Instant;

use copper_cut::autopilot::pace_to;
use copper_cut::car;
use copper_cut::chase::{self, Chase, Seen, Shot};
use copper_cut::driving::Controls;
use copper_cut::flow::dip;
use copper_cut::look;
use copper_cut::route::Route;
use copper_cut::scenery::{self, CarPose};
use copper_cut::shown::STEERING_WHEEL;
use copper_cut::sim::Sim;
use copper_cut::views::View;
use vibe_engine::core::Pose;
use vibe_engine::ecs::Entity;
use vibe_engine::physics::{PhysicsWorld, VehicleDrive, VehicleState};
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;

/// How long a frame is, in seconds.
pub(super) const FRAME: f32 = 1.0 / 60.0;
/// One of so many frames is a picture of the film.
const EVERY: usize = 2;

/// What a hand holds in a swing, one after the other: the steering, with the throttle always
/// down, and for how many steps. Into the wall, straight on, and into the wall again.
const HELD: [(f32, usize); 3] = [(-1.0, 300), (0.0, 90), (-1.0, 300)];

/// A frame of the drive.
pub(super) struct Frame {
    /// The station of the survey.
    pub station: f64,
    /// Where the car is.
    pub body: Transform,
    /// How its wheels and its dial stand.
    pub pose: CarPose,
    /// The camera of each view, in the order of the views.
    pub shots: Vec<Shot>,
    /// What stands on the screen.
    pub texts: Vec<TextOnScreen>,
    /// The stops by which the picture is darker while the car is put back.
    pub dark: f32,
}

/// Who drives a film.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Drives {
    /// The own driver of the game, to the end.
    Itself,
    /// The own driver up to a station, and a hand that holds the car into the wall from there.
    Swing(f64),
    /// The keys in the file `keys.json` of the folder, in the game itself.
    Keys,
}

/// Draws the route from each of the `views`: as a film, or only for its times.
pub fn draw(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    (route, pack): (&Route, &Path),
    views: &[View],
    (folder, is_film, drives): (&Path, bool, Drives),
) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let mut frames = match drives {
        Drives::Itself => frames(route, pack, views, None)?,
        Drives::Swing(from) => frames(route, pack, views, Some(from))?,
        Drives::Keys => super::keys::frames(route, views, folder, super::size())?,
    };
    if let Drives::Swing(from) = drives {
        let begins = frames.iter().position(|frame| frame.station >= from);
        frames.drain(..begins.unwrap_or(0).saturating_sub(60));
    }
    println!(
        "{} frames, {:.1} s",
        frames.len(),
        frames.len() as f32 * FRAME
    );
    renderer.set_frame_seconds(FRAME);
    for (number, &view) in views.iter().enumerate() {
        super::route::show(renderer, view);
        if let Some(first) = frames.first() {
            put(renderer, car, first, number);
            renderer.run(super::BEFORE)?;
        }
        let start = Instant::now();
        if is_film {
            film(renderer, car, (&frames, number), folder, view)?;
        } else {
            times(renderer, car, (&frames, number), folder, view)?;
        }
        println!("{}: {:.0} s", view.name(), start.elapsed().as_secs_f32());
    }
    Ok(())
}

/// Drives the route and keeps what a picture needs of each step.
fn frames(
    route: &Route,
    pack: &Path,
    views: &[View],
    swing: Option<f64>,
) -> Result<Vec<Frame>, String> {
    let mut cameras: Vec<Chase> = views.iter().map(|_| Chase::default()).collect();
    for (camera, &view) in cameras.iter_mut().zip(views) {
        camera.choose(view);
    }
    let (mut frames, mut rolled) = (Vec::new(), [0.0; 4]);
    let see = |sim: &Sim| {
        let body = sim.transform();
        let seen = Seen {
            entity: sim.car,
            body: Pose::of(&body),
            velocity: sim.velocity(),
            station: sim.place.map(|(station, _)| station),
            seat: None,
        };
        let solid = sim.app.world().resource::<PhysicsWorld>();
        let shots = cameras.iter_mut();
        frames.push(Frame {
            station: sim.surveyed(),
            body,
            pose: pose(sim, &mut rolled),
            shots: shots
                .map(|camera| camera.shot(&seen, (&route.course, solid), FRAME))
                .collect(),
            texts: Vec::new(),
            dark: 0.0,
        });
    };
    match swing {
        Some(from) => swung(route, pack, from, see)?,
        None => drop(super::route::driven(route, pack, see)?),
    }
    Ok(frames)
}

/// Drives by itself up to a station and holds the car into the wall on the right from there.
/// After each step `each` sees where everything is.
fn swung(route: &Route, pack: &Path, from: f64, mut each: impl FnMut(&Sim)) -> Result<(), String> {
    let mut sim = super::route::at_the_start(route, pack)?;
    let mut steps = 0;
    while sim.surveyed() < from {
        steps += 1;
        if steps > super::route::MOST {
            return Err(format!("the car did not come to {from:.0} m"));
        }
        sim.line.1 = Some(pace_to(route.end, sim.surveyed()));
        sim.step_with_autopilot();
        each(&sim);
    }
    for (steer, count) in HELD {
        for _ in 0..count {
            sim.step(Controls {
                steer,
                throttle: 1.0,
                brake: 0.0,
            });
            each(&sim);
        }
    }
    Ok(())
}

/// How the wheels, the steering wheel and the needle stand after a step, as the game shows them.
fn pose(sim: &Sim, rolled: &mut [f32; 4]) -> CarPose {
    let (tune, world) = (car::tune(), sim.app.world());
    if let Some(state) = world.get::<VehicleState>(sim.car) {
        for ((rolled, wheel), of) in rolled.iter_mut().zip(&state.wheels).zip(&tune.wheels) {
            *rolled = (*rolled + wheel.speed / of.radius * FRAME) % std::f32::consts::TAU;
        }
    }
    let asked = world.get::<VehicleDrive>(sim.car);
    let steer = |wheel: usize| {
        let wheel = asked.and_then(|asked| asked.wheels.get(wheel));
        wheel.map_or(0.0, |wheel| wheel.steer)
    };
    let (left, right) = (steer(0), steer(1));
    let inner = if left.abs() > right.abs() {
        left
    } else {
        right
    };
    CarPose {
        travel: sim.travel(),
        steer: f32::midpoint(left, right),
        rolled: *rolled,
        steering_wheel: inner * STEERING_WHEEL,
        rpm: sim.driver.gearbox.rpm,
    }
}

/// Puts the car and the camera of a view where they are in a frame.
fn put(renderer: &mut HeadlessRenderer, car: Entity, frame: &Frame, view: usize) {
    let shot = &frame.shots[view];
    let world = renderer.world_mut();
    if let Some(mut place) = world.get_mut::<Transform>(car) {
        *place = super::model(&frame.body);
    }
    scenery::pose_at_once(world, car, frame.pose);
    let mut written = world.query_filtered::<Entity, With<TextOnScreen>>();
    let written: Vec<Entity> = written.iter(world).collect();
    for text in written {
        world.despawn(text);
    }
    for text in &frame.texts {
        world.spawn(text.clone());
    }
    for mut camera in world.query::<&mut Camera>().iter_mut(world) {
        *camera = chase::lens(shot.view, shot.of == View::Seat);
    }
    look::expose(world, shot.of == View::Seat);
    dip::darken(world, frame.dark);
    renderer.move_camera(shot.place, shot.turned);
}

/// Draws every frame and gives every second one to the film.
fn film(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    (frames, number): (&[Frame], usize),
    folder: &Path,
    view: View,
) -> Result<(), String> {
    let name = format!("view-{}", view.number() + 1);
    let mut to = None;
    let mut places = String::from("picture,seconds,station\n");
    for (at, frame) in frames.iter().enumerate() {
        put(renderer, car, frame, number);
        if at % EVERY != 0 {
            renderer.run(1)?;
            continue;
        }
        let picture = renderer.render(1)?;
        let film = match &mut to {
            Some(film) => film,
            None => to.insert(ffmpeg(
                picture.dimensions(),
                &folder.join(&name).with_extension("mp4"),
            )?),
        };
        let input = film.stdin.as_mut().ok_or("ffmpeg takes no pictures")?;
        input
            .write_all(picture.as_raw())
            .map_err(|error| format!("ffmpeg stopped: {error}"))?;
        let seconds = at as f32 * FRAME;
        places += &format!("{},{seconds:.3},{:.2}\n", at / EVERY, frame.station);
    }
    if let Some(mut film) = to {
        // The end of its input ends the film.
        drop(film.stdin.take());
        let ended = film.wait().map_err(|error| error.to_string())?;
        if !ended.success() {
            return Err(format!("ffmpeg: {ended}"));
        }
    }
    keep(&folder.join(name).with_extension("csv"), &places)
}

/// An `ffmpeg` that makes a film of the pictures that it is given.
fn ffmpeg((wide, high): (u32, u32), to: &Path) -> Result<Child, String> {
    let rate = (1.0 / FRAME / EVERY as f32).round();
    Command::new("ffmpeg")
        .args(["-loglevel", "error", "-y", "-f", "rawvideo"])
        .args(["-pix_fmt", "rgba", "-s", &format!("{wide}x{high}")])
        .args(["-r", &rate.to_string(), "-i", "-"])
        .args(["-vf", "scale=out_color_matrix=bt709:out_range=tv"])
        .args(["-c:v", "libx264", "-preset", "fast", "-crf", "15"])
        .args(["-pix_fmt", "yuv420p", "-colorspace", "bt709"])
        .args(["-color_primaries", "bt709", "-color_trc", "bt709"])
        .args(["-movflags", "+faststart"])
        .arg(to)
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|error| format!("ffmpeg does not start: {error}"))
}

/// Draws every frame and keeps what each costs.
fn times(
    renderer: &mut HeadlessRenderer,
    car: Entity,
    (frames, number): (&[Frame], usize),
    folder: &Path,
    view: View,
) -> Result<(), String> {
    renderer.set_measuring(true);
    // The times of a frame are known some frames later.
    let mut parts = HashMap::new();
    let mut lines = Vec::new();
    for frame in frames {
        put(renderer, car, frame, number);
        let index = renderer.frame_index();
        let start = Instant::now();
        renderer.run(1)?;
        let whole = start.elapsed().as_secs_f64() * 1000.0;
        let counts = renderer.frame_counts();
        if let Some(known) = renderer.frame_times() {
            let steps = known.steps.iter().map(|step| step.cpu);
            let cpu = steps.chain(known.passes.iter().map(|pass| pass.cpu));
            let gpu = known.passes.iter().filter_map(|pass| pass.gpu);
            let sums = [cpu.sum(), gpu.sum::<std::time::Duration>()];
            parts.insert(known.frame, sums.map(|sum| sum.as_secs_f64() * 1000.0));
        }
        let work = (counts.draw_calls, counts.triangles);
        lines.push((index, frame.station, whole, work));
    }
    renderer.set_measuring(false);
    let mut told = String::from("seconds,station,ms,processor_ms,card_ms,draws,triangles\n");
    for (at, (index, station, whole, (draws, triangles))) in lines.into_iter().enumerate() {
        let [cpu, gpu] = parts.get(&index).copied().unwrap_or([f64::NAN; 2]);
        let seconds = at as f32 * FRAME;
        told += &format!(
            "{seconds:.3},{station:.2},{whole:.3},{cpu:.3},{gpu:.3},{draws},{triangles}\n"
        );
    }
    let file = format!("times-{}.csv", view.number() + 1);
    keep(&folder.join(file), &told)
}

pub(super) fn keep(file: &Path, text: &str) -> Result<(), String> {
    std::fs::write(file, text).map_err(|error| format!("{}: {error}", file.display()))
}
