//! Pictures of another route: `... --bin stills -- <folder> route [stations]`.
//!
//! The car stands at each station in the right lane, every 120 m if none is named. It is drawn
//! from the seat and from outside. `size` draws it at the first station from behind, from the
//! side and from straight above, to compare it with the width of the road. The eye at its side is
//! 8 m to the right, so a station with nothing there shows it best, such as one beside water.

use std::path::Path;
use std::time::Instant;

use copper_cut::chase::{Eye, SEAT, SEAT_DOWN};
use copper_cut::look;
use copper_cut::route::{self, Route};
use copper_cut::scenery::{self, CarView, Kits};
use vibe_engine::ecs::Entity;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;

/// How far apart the pictures are when no station is named, in metres.
const APART: usize = 120;
/// The eye behind the car at rest: how far behind it and how high over the road it is, how far
/// before the car it looks, in metres, and its angle of view, in degrees.
const OUTSIDE: (f32, f32, f32, f32) = (7.35, 3.2, 13.0, 50.0);
/// The eye straight above: how high it is, and how much of the road its picture shows from top
/// to bottom, in metres. From so high the roof of the car looks only 3% larger than it is.
const ABOVE: (f32, f32) = (40.0, 12.0);
/// What is higher than this over the road is not drawn from above, in metres: the crowns of the
/// trees would hide the car.
const CUT: f32 = 4.0;

/// Whether these pictures are asked for.
pub fn is_asked(name: &str) -> bool {
    name == "route" || name == "size"
}

/// Draws the pictures that are `asked` for into `folder`.
pub fn draw(kits: &Kits, size: (u32, u32), folder: &str, asked: &[String]) -> Result<(), String> {
    let pack = route::folder().ok_or("COPPER_ROUTE names no folder")?;
    let route = route::read(&pack)?;
    let start = Instant::now();
    let (mut renderer, car) = super::scene(kits, size)?;
    println!("{}, {} x {}", renderer.gpu(), size.0, size.1);
    renderer.run(1)?;
    println!("read in {:.1} s", start.elapsed().as_secs_f32());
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
    for at in stations {
        draw_place(&mut renderer, car, &route, at, folder)?;
    }
    Ok(())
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
        (CarView::Outside, "outside", outside(&stands)),
    ] {
        scenery::show_view(renderer.world_mut(), view);
        look::expose(renderer.world_mut(), view == CarView::Seat);
        let lens = Camera::perspective(eye.view, 0.1, 4000.0);
        let to = folder.join(format!("{name}-{at:04.0}"));
        super::draw(renderer, car, stands, &eye, lens, &to)?;
    }
    Ok(())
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

/// The eye of the driver of a car that stands.
fn seat(car: &Transform) -> Eye {
    let place = car.position - car.up() * super::PUT_AT + car.rotation * SEAT.0;
    let down = Quat::from_rotation_x(-SEAT_DOWN.to_radians());
    Eye {
        place,
        aim: place + car.rotation * down * Vec3::NEG_Z,
        view: SEAT.1,
        roll: 0.0,
    }
}

/// The eye behind a car that stands.
fn outside(car: &Transform) -> Eye {
    let (behind, high, ahead, view) = OUTSIDE;
    Eye {
        place: car.position - car.forward() * behind + Vec3::Y * high,
        aim: car.position + car.forward() * ahead,
        view,
        roll: 0.0,
    }
}
