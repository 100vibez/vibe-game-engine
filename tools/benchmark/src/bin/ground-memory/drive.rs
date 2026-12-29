//! A kart that coasts over a grid of heights: the kart of the tests of the vehicle, 190 kg
//! on four wheels of 0.3 m.

use std::time::Instant;

use vibe_engine::core::{App, Clock, CorePlugin, FixedTime, Transform};
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::physics::prelude::*;

use crate::counted;
use crate::posts::Posts;

/// From where to where the kart coasts, and how fast it starts.
pub struct Route {
    from: [f32; 2],
    to: [f32; 2],
    speed: f32,
}

impl Route {
    /// `x,z,to x,to z,m/s`.
    pub fn read(text: &str) -> Result<Self, String> {
        let numbers: Result<Vec<f32>, _> = text.split(',').map(str::parse).collect();
        let numbers = numbers.map_err(|err| format!("--drive: {err}"))?;
        let [x, z, to_x, to_z, speed] = numbers[..] else {
            return Err("--drive needs x, z, to x, to z and the speed".into());
        };
        Ok(Self {
            from: [x, z],
            to: [to_x, to_z],
            speed,
        })
    }
}

/// What a drive showed.
pub struct Driven {
    spacing: f32,
    /// What the collider holds, in bytes.
    bytes: usize,
    /// The place of the body after each step.
    path: Vec<Vec3>,
    /// The steps in which a wheel had no ground, counted from the first.
    in_the_air: Vec<usize>,
    /// The median time of a step, in ms.
    step_ms: f64,
}

fn wheel(x: f32, z: f32) -> Wheel {
    Wheel {
        centre: Vec3::new(x, 0.3, z),
        radius: 0.3,
        rest_load: 466.0,
        spring: 12_000.0,
        damper: 850.0,
        droop: 0.035,
        bump: 0.065,
        second_spring: 60_000.0,
        second_from: 0.05,
        peak_slip: 0.0,
    }
}

fn kart(app: &mut App, at: Transform, velocity: Vec3) -> vibe_engine::ecs::Entity {
    let tune = Vehicle {
        wheels: vec![
            wheel(-0.61, -0.6),
            wheel(0.61, -0.6),
            wheel(-0.63, 0.6),
            wheel(0.63, 0.6),
        ],
        grip: vec![1.55, 0.8],
        ..Vehicle::default()
    };
    let mass =
        BodyMass::new(190.0, Vec3::new(90.0, 99.0, 72.0)).with_centre(Vec3::new(0.0, 0.27, 0.0));
    let shell =
        Collider::cuboid(0.8, 0.5, 0.96).with_local_pose(Vec3::new(0.0, 0.65, 0.0), Vec3::ZERO);
    let entity = app
        .world_mut()
        .spawn((at, RigidBodyType::Dynamic, shell, mass, tune));
    app.world_mut().insert(entity, Velocity::linear(velocity));
    entity
}

fn step(app: &mut App) {
    let step = app.world().resource::<FixedTime>().step();
    app.world_mut().resource_mut::<Clock>().set_frame(step);
    app.update();
}

/// An app with physics and the grid as its ground, and the bytes that the ground holds.
fn world_with(grid: &Posts) -> (App, usize) {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    step(&mut app);
    let before = counted::in_use();
    let ground = Collider::heights(&HeightGrid {
        posts: grid.count.map(|posts| posts as u32),
        spacing: grid.spacing,
        heights: &grid.heights,
        holes: &grid.holes,
    });
    let middle = grid.middle();
    let place = Transform::from_position(Vec3::new(middle[0], 0.0, middle[1]));
    app.world_mut()
        .spawn((place, ground.expect("the grid can be a collider")));
    step(&mut app);
    let bytes = counted::in_use() - before;
    (app, bytes)
}

/// Coasts along the route over the grid, until the kart has gone as far as the route is long.
pub fn over(grid: &Posts, route: &Route) -> Driven {
    let (mut app, bytes) = world_with(grid);
    let from = Vec3::new(route.from[0], 0.0, route.from[1]);
    let way = Vec3::new(route.to[0], 0.0, route.to[1]) - from;
    let (along, length) = (way.normalize(), way.length());
    let start = from + Vec3::Y * (grid.near(from.x, from.z) + 0.02);
    let turn = Quat::from_rotation_arc(Vec3::NEG_Z, along);
    let at = Transform::from_position(start).with_rotation(turn);
    let entity = kart(&mut app, at, along * route.speed);
    let (mut path, mut in_the_air, mut times) = (Vec::new(), Vec::new(), Vec::new());
    while path.len() < 3000 {
        let clock = Instant::now();
        step(&mut app);
        times.push(clock.elapsed().as_secs_f64() * 1000.0);
        let world = app.world();
        let state = world.get::<VehicleState>(entity).expect("a state");
        if state.wheels.iter().any(|wheel| wheel.ground.is_none()) {
            in_the_air.push(path.len());
        }
        let body = world.get::<Transform>(entity).expect("a place").position;
        path.push(body);
        if (body - start).dot(along) >= length {
            break;
        }
    }
    times.sort_by(f64::total_cmp);
    Driven {
        spacing: grid.spacing,
        bytes,
        path,
        in_the_air,
        step_ms: times[times.len() / 2],
    }
}

/// Prints what each drive showed, and how far the two were apart.
pub fn compare(driven: &[Driven; 2]) {
    for drive in driven {
        let rises = drive
            .path
            .windows(2)
            .map(|pair| (pair[1].y - pair[0].y).abs());
        let steps = drive.path.windows(3);
        let jolts = steps.map(|three| (three[2].y - 2.0 * three[1].y + three[0].y).abs());
        println!(
            "posts {} m apart: the collider and what physics keeps of it {:.1} MB; {} steps, a wheel without ground in the steps {:?}; the body rose or fell at most {:.1} mm a step, and that changed at most {:.2} mm from step to step; a step took {:.3} ms (median)",
            drive.spacing,
            drive.bytes as f64 / 1e6,
            drive.path.len(),
            drive.in_the_air,
            rises.fold(0.0_f32, f32::max) * 1000.0,
            jolts.fold(0.0_f32, f32::max) * 1000.0,
            drive.step_ms,
        );
    }
    let pairs = driven[0].path.iter().zip(&driven[1].path);
    let apart = pairs.map(|(fine, thin)| ((fine.y - thin.y).abs(), fine.distance(*thin)));
    let (up, whole) = apart.fold((0.0_f32, 0.0_f32), |most, now| {
        (most.0.max(now.0), most.1.max(now.1))
    });
    println!(
        "the two drives: the bodies were at most {:.1} mm apart in height and {:.1} mm in all, step for step",
        up * 1000.0,
        whole * 1000.0
    );
}
