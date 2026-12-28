//! Pictures of the wheels in their arches, for a new body of the car.
//!
//! With `COPPER_ARCHES=<folder>` the program puts the car beside the grate and writes, from
//! close by: the front wheels at full lock to the left and to the right, each from both
//! front corners and from the driver's seat, where the hands and the arms follow the wheel,
//! and then every frame of the car dropped from 0.3 m onto its wheels, from
//! its left side, with the travel of the four wheels in the log. In the frame with the most
//! travel the wheels are at the stops of the springs.

use std::path::PathBuf;
use std::time::Duration;

use vibe_engine::core::{Clock, EndRequest};
use vibe_engine::ecs::{Commands, OptionalRes, Query, Res, ResMut, With};
use vibe_engine::physics::Velocity;
use vibe_engine::prelude::*;
use vibe_engine::render::RenderCaptureRequest;

use crate::chase::{Chase, Eye};
use crate::driving::Controls;
use crate::game::{Car, Driven, Keys};

/// The frames that a picture of the lock waits for the wheels, and those of the drop.
const FRAMES: (u32, u32) = (60, 50);
/// How high the car is dropped from, in metres.
const DROP: f32 = 0.3;
/// The pictures of the lock: the steering, and the side of the car that the eye is on. No
/// side is the driver's seat.
const LOCKS: [(&str, f32, f32); 6] = [
    ("lock-left-from-the-left", 1.0, -1.0),
    ("lock-left-from-the-right", 1.0, 1.0),
    ("lock-right-from-the-left", -1.0, -1.0),
    ("lock-right-from-the-right", -1.0, 1.0),
    ("lock-left-from-the-seat", 1.0, 0.0),
    ("lock-right-from-the-seat", -1.0, 0.0),
];

/// The pictures of the arches that are being made.
#[derive(Debug, Clone)]
pub struct Arches {
    /// Where the pictures go.
    folder: PathBuf,
    /// The frames since everything was read.
    frames: u32,
    /// The frames in which everything was read.
    ready: u32,
}
resource!(Arches);

/// Whether the pictures of the arches are asked for.
#[must_use]
pub fn is_asked() -> bool {
    std::env::var_os("COPPER_ARCHES").is_some()
}

/// Sets the pictures up, when they are asked for.
pub fn set_up(app: &mut App) {
    let Some(folder) = std::env::var_os("COPPER_ARCHES") else {
        return;
    };
    app.insert_resource(Arches {
        folder: PathBuf::from(folder),
        frames: 0,
        ready: 0,
    });
    app.add_system(shoot.after(crate::game::read_keys));
}

/// An eye at a front corner of the car, on the side `side` of it, that looks at the front
/// wheel of that side.
fn at_the_corner(car: &Transform, side: f32) -> Eye {
    let (ahead, aside, up) = (car.forward(), car.right() * side, car.up());
    Eye {
        place: car.position + ahead * 3.3 + aside * 2.3 + up * 0.45,
        aim: car.position + ahead * 1.45 + aside * 0.8 + up * 0.25,
        view: 30.0,
        roll: 0.0,
    }
}

/// An eye at the left side of the car, at the height of its wheels.
fn at_the_side(car: &Transform) -> Eye {
    let (aside, up) = (-car.right(), car.up());
    Eye {
        place: car.position + aside * 4.6 + up * 0.35,
        aim: car.position + up * 0.3,
        view: 36.0,
        roll: 0.0,
    }
}

/// Holds the steering at `lock.0` and puts the eye at the side `lock.1` of the car, or in
/// the driver's seat for no side.
fn turn_the_wheels(lock: (f32, f32), car: &Transform, keys: &mut Keys, chase: &mut Chase) {
    keys.controls = Controls {
        steer: lock.0,
        ..Controls::default()
    };
    let from_the_seat = lock.1 == 0.0;
    chase.fixed = (!from_the_seat).then(|| at_the_corner(car, lock.1));
    chase.from_the_seat = from_the_seat;
}

/// One frame of the pictures.
fn shoot(
    mut arches: ResMut<Arches>,
    mut clock: ResMut<Clock>,
    mut state: (ResMut<Keys>, ResMut<Chase>, ResMut<EndRequest>),
    driven: Res<Driven>,
    queue: OptionalRes<AssetQueue>,
    mut cars: Query<(&mut Transform, &mut Velocity), With<Car>>,
    mut commands: Commands,
) {
    clock.set_frame(Duration::from_secs(1) / 60);
    let (keys, chase, end) = (&mut state.0, &mut state.1, &mut state.2);
    keys.check = None;
    let Some((mut car, mut velocity)) = cars.iter_mut().next() else {
        return;
    };
    if !crate::film::is_ready(&mut arches.ready, &queue) {
        return;
    }
    let frame = arches.frames;
    arches.frames += 1;
    if frame == 0 {
        // Beside the grate, where the sun reaches the road.
        keys.check = Some(1);
        return;
    }
    let mut picture = |name: String| {
        commands.insert_resource(RenderCaptureRequest {
            path: arches.folder.join(name),
            frame_index: 0,
            captured: false,
        });
    };
    let (shot, within) = (frame / FRAMES.0, frame % FRAMES.0);
    if let Some((name, steer, side)) = LOCKS.get(shot as usize) {
        turn_the_wheels((*steer, *side), &car, keys, chase);
        if within == FRAMES.0 - 2 {
            log::info!("{name}: the wheels are turned by {:?}", driven.steers);
            picture(format!("{name}.png"));
        }
        return;
    }
    let dropped = frame - FRAMES.0 * LOCKS.len() as u32;
    if dropped == 0 {
        let up = car.up();
        car.position += up * DROP;
        *velocity = Velocity::default();
        chase.fixed = Some(at_the_side(&car));
        chase.from_the_seat = false;
    } else if dropped <= FRAMES.1 {
        let travel = driven.travel.map(|travel| (travel * 1000.0).round());
        log::info!("drop-{dropped:02}: the travel of the wheels in mm {travel:?}");
        picture(format!("drop-{dropped:02}.png"));
    } else {
        end.ask();
    }
}
