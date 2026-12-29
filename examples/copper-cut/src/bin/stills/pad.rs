//! The car alone on a level pad under the light of the road, as the look sheet of the car
//! asks for it: the eyes of the accepted paintings, each with the sun on the side that it
//! sees, and the same with a flag in the beam of the sun.
//!
//! `... --bin stills -- <folder> pad-front pad-left pad-rear` writes them. The quarters are
//! 5000 x 2770 on the sheet and the side 5000 x 1600 (`COPPER_SIZE`). `COPPER_PAD_FLAG=1`
//! puts the flag up. `pad-seat` is the driver's seat with the sun straight ahead.

use std::path::Path;

use copper_cut::chase::{self, Eye, CHECKS};
use copper_cut::look;
use copper_cut::scenery::{self, CarView, Kits};
use vibe_engine::ecs::Entity;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::ReflectionProbe;

/// What an eye of the pad sees through: an angle of view in degrees, or, for a picture
/// without perspective, the height of what it shows in metres.
#[derive(Clone, Copy)]
enum Lens {
    Angle(f32),
    Height(f32),
}

/// An eye of the sheet. Lengths are in metres from the middle between the axles on the
/// ground: to the left of the car, towards its nose, and up.
struct Pose {
    name: &'static str,
    /// How far to the left of the nose the sun stands, in degrees: the heading of the sheet
    /// taken from the 99 degrees of its light.
    sun_left: f32,
    eye: Vec3,
    along: Vec3,
    /// How far the picture is turned with the clock, in degrees.
    roll: f32,
    lens: Lens,
}

/// The eyes of the two quarters are those that the model pass fitted to the paintings
/// (cameras-quarter.json of p1-C3), the side is the drawing of 1000 pixels a metre.
const POSES: [Pose; 3] = [
    Pose {
        name: "pad-front",
        sun_left: 45.0,
        eye: Vec3::new(8.0134, 13.6364, 0.7830),
        along: Vec3::new(-0.5130, -0.8583, -0.0100),
        roll: 0.17625,
        lens: Lens::Angle(9.799),
    },
    Pose {
        name: "pad-left",
        sun_left: 90.0,
        eye: Vec3::new(30.0, 0.06, 0.58),
        along: Vec3::new(-1.0, 0.0, 0.0),
        roll: 0.0,
        lens: Lens::Height(1.6),
    },
    Pose {
        name: "pad-rear",
        sun_left: 135.0,
        eye: Vec3::new(17.0113, -32.4313, 1.1548),
        along: Vec3::new(-0.4669, 0.8842, -0.0132),
        roll: -0.09078,
        lens: Lens::Angle(4.400),
    },
];

/// Whether a name on the command line is a picture of the pad.
pub fn is_asked(name: &str) -> bool {
    name.starts_with("pad-")
}

/// Draws the pictures of the pad that are asked for.
pub fn draw(kits: &Kits, size: (u32, u32), folder: &str, asked: &[String]) -> Result<(), String> {
    let (mut renderer, car) = scene(kits, size)?;
    println!("{}, {} x {}", renderer.gpu(), size.0, size.1);
    let is_asked = |name: &str| asked.iter().any(|asked| asked == name);
    for pose in POSES.iter().filter(|pose| is_asked(pose.name)) {
        scenery::show_view(renderer.world_mut(), CarView::Outside);
        look::expose(renderer.world_mut(), false);
        // `COPPER_PAD_SUN_LEFT` turns the car to another side of the sun, for a test.
        let asked = std::env::var("COPPER_PAD_SUN_LEFT").ok();
        let sun_left = asked.and_then(|degrees| degrees.parse().ok());
        let body = body(sun_left.unwrap_or(pose.sun_left));
        let left = -body.right();
        let from = |v: Vec3| left * v.x + body.forward() * v.y + body.up() * v.z;
        // The eyes are measured from the ground under the car, and the car is drawn that
        // much under where its body is put.
        let ground = body.position - body.up() * super::PUT_AT;
        let place = ground + from(pose.eye);
        let eye = Eye {
            place,
            aim: place + from(pose.along) * 20.0,
            view: 0.0,
            roll: pose.roll,
        };
        let to = Path::new(folder).join(pose.name);
        super::draw(&mut renderer, car, body, &eye, camera(pose.lens), &to)?;
    }
    if is_asked("pad-seat") {
        scenery::show_view(renderer.world_mut(), CarView::Seat);
        look::expose(renderer.world_mut(), true);
        let body = body(0.0);
        let check = CHECKS.iter().find(|check| check.from_the_seat);
        let check = check.ok_or("no check is from the seat")?;
        let (stands, eye) = (chase::stands(check), check.eye());
        let moved = |point: Vec3| {
            body.position + body.rotation * (stands.rotation.inverse() * (point - stands.position))
        };
        let eye = Eye {
            place: moved(eye.place),
            aim: moved(eye.aim),
            ..eye
        };
        let to = Path::new(folder).join("pad-seat");
        super::draw(
            &mut renderer,
            car,
            body,
            &eye,
            camera(Lens::Angle(eye.view)),
            &to,
        )?;
    }
    Ok(())
}

fn camera(lens: Lens) -> Camera {
    match lens {
        Lens::Angle(degrees) => Camera::perspective(degrees, 0.1, 4000.0),
        Lens::Height(metres) => Camera::orthographic(metres, 0.1, 400.0),
    }
}

/// Where the body stands on the pad so that the sun is `sun_left` degrees to the left of its
/// nose. The sun stays where the look has it, and the car turns.
fn body(sun_left: f32) -> Transform {
    let sun = look::towards_sun();
    let nose = sun.x.atan2(sun.z) - sun_left.to_radians();
    // A body looks along -Z.
    let turned = Quat::from_rotation_y(nose + std::f32::consts::PI);
    Transform::from_position(Vec3::Y * super::PUT_AT).with_rotation(turned)
}

/// The pad with the light of the road and the car.
fn scene(kits: &Kits, size: (u32, u32)) -> Result<(HeadlessRenderer, Entity), String> {
    let mut scene = SceneDocument::new("Pad");
    scene.spawn_camera().build();
    look::dress(&mut scene);
    let mut renderer = HeadlessRenderer::new(scene, look::render_config(), size.0, size.1)?;
    let world = renderer.world_mut();
    world.insert_resource(kits.root());
    // Dry asphalt, as the sheet of the road has it.
    let asphalt = Material {
        base_color: Vec4::new(0.09, 0.09, 0.095, 1.0),
        roughness: 0.62,
        ..Default::default()
    };
    let ground = Transform::from_position(Vec3::Y * -0.1).with_scale(Vec3::new(600.0, 0.2, 600.0));
    world.spawn((Name::new("Pad"), ground, Mesh::cube(), asphalt));
    // What is near mirrors in the car from a box whose middle is beside it, on the side of
    // the eyes: from there the car is one of the things around, and not what the box is in.
    let beside = Vec3::new(0.0, 1.5, 0.0) + look::towards_sun().with_y(0.0).normalize() * 6.0;
    let probe = ReflectionProbe::new(34.0, 14.0, 34.0).with_border(4.0);
    // `COPPER_PAD_BOX=0` leaves the box out, to see what the car has from it.
    if std::env::var("COPPER_PAD_BOX").as_deref() != Ok("0") {
        world.spawn((
            Name::new("Pad box"),
            Transform::from_position(beside),
            probe,
        ));
    }
    if std::env::var_os("COPPER_PAD_FLAG").is_some() {
        flag(world);
    }
    let car = scenery::place_car(world, kits)?;
    Ok((renderer, car))
}

/// A black board in the beam of the sun, far enough to be small in what the car mirrors and
/// large enough to shade all of it.
fn flag(world: &mut World) {
    let middle = Vec3::Y * 0.6;
    let place = middle + look::towards_sun() * 40.0;
    let board = Transform::from_position(place)
        .with_rotation(chase::looking(place, middle, 0.0))
        .with_scale(Vec3::new(8.0, 3.0, 0.2));
    let black = Material {
        base_color: Vec4::new(0.01, 0.01, 0.01, 1.0),
        roughness: 1.0,
        ..Default::default()
    };
    world.spawn((Name::new("Flag"), board, Mesh::cube(), black));
}
