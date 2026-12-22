//! The three rooms, of grey boxes, side by side along x.

use vibe_engine::prelude::*;

use crate::shadow::ShadowPlane;

/// The distance between the rooms.
pub const SPACING: f32 = 60.0;
/// The height of the light, in the hand and on a pedestal.
pub const LIGHT_HEIGHT: f32 = 1.5;
/// How far the ledges go under the edge of a shadow plane, so that no gap is left.
const OVERLAP: f32 = 0.3;

const STONE: Vec3 = Vec3::new(0.42, 0.42, 0.45);
const BRONZE: Vec3 = Vec3::new(0.75, 0.4, 0.12);
const GREY: Vec3 = Vec3::new(0.3, 0.3, 0.33);
const EXIT: Vec3 = Vec3::new(0.2, 0.7, 0.5);

pub struct Room {
    pub name: &'static str,
    pub hint: &'static str,
    pub plane: ShadowPlane,
    /// The ground points of the pedestals; the light starts on the first.
    pub pedestals: Vec<Vec3>,
    /// Where the player starts, on the ground.
    pub start: Vec3,
    /// The middle of the exit, on the ground.
    pub exit: Vec3,
    pub wheel: Option<Vec3>,
}

/// An object whose shadow can be walked on. The bar of a wheel keeps its place on it.
#[derive(Clone, Copy)]
pub struct Marked {
    pub room: usize,
    /// For a part of a wheel: its middle against the hub, before the wheel turns.
    pub on_wheel: Option<Vec3>,
}
vibe_engine::component!(Marked);

/// What the capture draws too: everything with a mesh.
#[derive(Clone, Copy)]
pub struct Shown;
vibe_engine::component!(Shown);

pub fn material(color: Vec3) -> Material {
    Material {
        base_color: color.extend(1.0),
        metallic: 0.0,
        roughness: 0.85,
        ..Default::default()
    }
}

pub fn glow(color: Vec3, luminance: f32) -> Material {
    Material {
        emissive: color,
        emissive_intensity: luminance,
        ..material(Vec3::ZERO)
    }
}

pub fn drawn_box(world: &mut World, place: Transform, look: Material) -> Entity {
    world.spawn((
        place,
        GlobalTransform::from(place),
        Mesh::cube(),
        look,
        Shown,
    ))
}

fn solid(world: &mut World, low: Vec3, high: Vec3, color: Vec3) -> Entity {
    let place = Transform::from_position((low + high) / 2.0).with_scale(high - low);
    let entity = drawn_box(world, place, material(color));
    world.insert(
        entity,
        (RigidBodyType::Static, Collider::cuboid(0.5, 0.5, 0.5)),
    );
    entity
}

/// A ledge with its top at height zero.
fn ledge(world: &mut World, x: [f32; 2], z: [f32; 2]) {
    let (low, high) = (Vec3::new(x[0], -5.0, z[0]), Vec3::new(x[1], 0.0, z[1]));
    solid(world, low, high, STONE);
}

fn pedestal(world: &mut World, at: Vec3) {
    let half = Vec3::new(0.17, 0.0, 0.17);
    solid(world, at - half, at + half + Vec3::Y * 1.2, GREY);
}

fn post(world: &mut World, room: usize, at: Vec3, size: Vec3) {
    let half = Vec3::new(size.x / 2.0, 0.0, size.z / 2.0);
    let post = solid(world, at - half, at + half + Vec3::Y * size.y, BRONZE);
    let on_wheel = None;
    world.insert(post, Marked { room, on_wheel });
}

fn exit(world: &mut World, at: Vec3) {
    for (offset, size) in [
        (Vec3::new(-0.7, 1.1, 0.0), Vec3::new(0.12, 2.2, 0.12)),
        (Vec3::new(0.7, 1.1, 0.0), Vec3::new(0.12, 2.2, 0.12)),
        (Vec3::new(0.0, 2.2, 0.0), Vec3::new(1.52, 0.12, 0.12)),
    ] {
        let place = Transform::from_position(at + offset).with_scale(size);
        drawn_box(world, place, glow(EXIT, 3.0));
    }
}

fn plane(x: f32, half_width: f32, chasm: f32) -> ShadowPlane {
    ShadowPlane {
        y: 0.0,
        min: Vec2::new(x - half_width, -chasm - OVERLAP),
        max: Vec2::new(x + half_width, OVERLAP),
    }
}

pub fn build(world: &mut World) -> Vec<Room> {
    vec![near_and_far(world), two_pedestals(world), wheel(world)]
}

/// (a) From the pedestal the shadow of the post ends in the air. From farther it is a bridge.
fn near_and_far(world: &mut World) -> Room {
    let chasm = 6.0;
    ledge(world, [-3.0, 3.0], [0.0, 9.0]);
    ledge(world, [-3.0, 3.0], [-chasm - 4.0, -chasm]);
    post(world, 0, Vec3::new(0.0, 0.0, 0.5), Vec3::new(0.7, 1.1, 0.2));
    let pedestals = vec![Vec3::new(0.0, 0.0, 2.1)];
    pedestal(world, pedestals[0]);
    let at = Vec3::new(0.0, 0.0, -chasm - 3.0);
    exit(world, at);
    Room {
        name: "1  Near and far",
        hint: "The bronze post throws a shadow you can walk on. It is too short.",
        plane: plane(0.0, 4.0, chasm),
        pedestals,
        start: Vec3::new(1.4, 0.0, 5.5),
        exit: at,
        wheel: None,
    }
}

/// (b) The path points away from the pedestal that has the light: one leads to the exit.
fn two_pedestals(world: &mut World) -> Room {
    let (x, chasm) = (SPACING, 6.0);
    ledge(world, [x - 4.0, x + 4.0], [0.0, 8.0]);
    ledge(world, [x - 5.0, x - 2.2], [-chasm - 3.5, -chasm]);
    ledge(world, [x + 2.4, x + 4.4], [-chasm - 1.5, -chasm]);
    let foot = Vec3::new(x, 0.0, 0.5);
    post(world, 1, foot, Vec3::new(0.7, 1.1, 0.2));
    let pedestals = vec![
        foot + Vec3::new(-1.35, 0.0, 2.75),
        foot + Vec3::new(1.35, 0.0, 2.75),
    ];
    for at in &pedestals {
        pedestal(world, *at);
    }
    let at = Vec3::new(x - 3.6, 0.0, -chasm - 2.6);
    exit(world, at);
    Room {
        name: "2  Two pedestals",
        hint: "The path points away from the light. Which pedestal?",
        plane: plane(x, 6.0, chasm),
        pedestals,
        start: Vec3::new(x, 0.0, 6.0),
        exit: at,
        wheel: None,
    }
}

/// (c) The bar of a lying wheel: the path turns as the bar turns.
fn wheel(world: &mut World) -> Room {
    let (x, chasm) = (2.0 * SPACING, 4.6);
    ledge(world, [x - 4.0, x + 4.0], [0.0, 8.0]);
    ledge(world, [x - 4.6, x - 1.2], [-chasm - 3.5, -chasm]);
    let hub = Vec3::new(x, 1.0, 0.9);
    let stand = Vec3::new(0.08, 0.0, 0.08);
    let foot = Vec3::new(hub.x, 0.0, hub.z);
    solid(world, foot - stand, foot + stand + Vec3::Y * 0.95, GREY);
    let part = drawn_box(
        world,
        Transform::from_position(hub).with_scale(Vec3::new(0.35, 0.06, 2.1)),
        material(BRONZE),
    );
    let on_wheel = Some(Vec3::new(0.0, 0.0, -0.55));
    world.insert(part, Marked { room: 2, on_wheel });
    let pedestals = vec![Vec3::new(x, 0.0, 1.9)];
    pedestal(world, pedestals[0]);
    let at = Vec3::new(x - 3.0, 0.0, -chasm - 2.6);
    exit(world, at);
    Room {
        name: "3  The wheel",
        hint: "Turn the wheel with Q and C. Its shadow turns with it.",
        plane: plane(x, 6.0, chasm),
        pedestals,
        start: Vec3::new(x + 1.5, 0.0, 5.0),
        exit: at,
        wheel: Some(hub),
    }
}
