//! What the demo is made of: the stone platform, the dropped cubes and spheres, the path of
//! gravel and wood with its character, the listener and the weather (REQ-AUDIO-030).

use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};
use vibe_engine::physics::{Collider, Velocity};
use vibe_engine::prelude::*;
use vibe_engine::Footsteps;

use super::{MeshType, PhysicsRenderable};

/// The surface of the platform.
pub(crate) const STONE: &str = "surfaces/stone.vsurface";
/// The surface of every cube and of the right half of the path.
pub(crate) const WOOD: &str = "surfaces/wood.vsurface";
/// The surface of every sphere.
pub(crate) const METAL: &str = "surfaces/metal.vsurface";
/// The surface of the left half of the path.
pub(crate) const GRAVEL: &str = "surfaces/gravel.vsurface";

/// The impulse, in N·s, above which a cube or a sphere is heard hitting something.
pub(crate) const IMPACT_THRESHOLD: f32 = 0.5;
/// Half the side of the platform, in metres; its top is at y = 0.
pub(crate) const PLATFORM_HALF: f32 = 10.0;
/// The middle line of the path, in metres along z, beyond the edge of the platform.
pub(crate) const PATH_Z: f32 = 12.0;
/// Half the width of the path along z.
pub(crate) const PATH_HALF_WIDTH: f32 = 1.0;
/// Half the length of each half of the path along x; the halves join at x = 0.
pub(crate) const PATH_HALF_LENGTH: f32 = 2.75;
/// The distance from the join at which the character stops, on either side.
pub(crate) const WALK_END: f32 = 5.0;
/// The height of the middle of the character over the ground it stands on.
const CHARACTER_HEIGHT: f32 = 0.92;
/// Where the one listener stands, between the platform and the path.
pub(crate) const LISTENER_AT: Vec3 = Vec3::new(0.0, 2.0, 10.5);

/// Every body that a drop key added, and the five cubes of the start: R removes them.
#[derive(Clone, Copy)]
pub(crate) struct Dropped;

/// The character that walks along the path.
#[derive(Clone, Copy)]
pub(crate) struct Walker;

/// The two halves of the path, for the tests and the README to name.
#[derive(Clone, Copy)]
pub(crate) struct Path {
    pub(crate) gravel: Entity,
    pub(crate) wood: Entity,
}

/// The random choices of the drops: their places, sizes, turns and colours.
pub(crate) struct DropRng(pub(crate) StdRng);

impl DropRng {
    /// Choices that follow from `seed`.
    pub(crate) fn seeded(seed: u64) -> Self {
        Self(StdRng::seed_from_u64(seed))
    }
}

/// Builds the scene: platform, path, character, listener, weather and five cubes.
pub(crate) fn setup_scene(world: &mut World) {
    world.spawn((
        Name::new("Platform"),
        Transform::from_xyz(0.0, -0.5, 0.0),
        GlobalTransform::default(),
        RigidBodyType::Static,
        Collider::cuboid(PLATFORM_HALF, 0.5, PLATFORM_HALF),
        Surface::new(STONE),
        renderable(
            [0.45, 0.45, 0.5, 1.0],
            Vec3::new(PLATFORM_HALF, 0.5, PLATFORM_HALF),
        ),
    ));
    let path = Path {
        gravel: spawn_path_half(world, -1.0, GRAVEL, [0.55, 0.52, 0.45, 1.0]),
        wood: spawn_path_half(world, 1.0, WOOD, [0.6, 0.38, 0.18, 1.0]),
    };
    world.insert_resource(path);
    spawn_character(world);
    let ear = Transform::from_position(LISTENER_AT);
    world.spawn((
        Name::new("Listener"),
        AudioListener::default(),
        ear,
        GlobalTransform::from(ear),
    ));
    world.spawn((
        Name::new("Weather"),
        RainSound::default(),
        WindSound::default(),
    ));
    for i in 0..5 {
        spawn_first_cube(world, i);
    }
    log::info!("Scene created: platform, path, character, listener, weather and 5 cubes");
}

/// One half of the path: `side` is -1 for the left half and 1 for the right half.
fn spawn_path_half(world: &mut World, side: f32, surface: &str, color: [f32; 4]) -> Entity {
    let half = Vec3::new(PATH_HALF_LENGTH, 0.5, PATH_HALF_WIDTH);
    world.spawn((
        Name::new(format!("Path {surface}")),
        Transform::from_xyz(side * PATH_HALF_LENGTH, -0.5, PATH_Z),
        GlobalTransform::default(),
        RigidBodyType::Static,
        Collider::cuboid(half.x, half.y, half.z),
        Surface::new(surface),
        renderable(color, half),
    ))
}

/// The character, standing still at the gravel end of the path.
fn spawn_character(world: &mut World) {
    world.spawn((
        Name::new("Walker"),
        Walker,
        Transform::from_xyz(-WALK_END, CHARACTER_HEIGHT, PATH_Z),
        GlobalTransform::default(),
        RigidBodyType::KinematicPositionBased,
        Collider::capsule(0.6, 0.3),
        CharacterController::default(),
        CharacterMotion::default(),
        Footsteps::default(),
        renderable([0.9, 0.85, 0.3, 1.0], Vec3::new(0.3, 0.9, 0.3)),
    ));
}

/// One of the five cubes of the start, the `i`th from the bottom.
fn spawn_first_cube(world: &mut World, i: u8) {
    let (at, half) = {
        let rng = &mut world.resource_mut::<DropRng>().0;
        let at = Vec3::new(
            rng.random_range(-3.0..3.0),
            5.0 + f32::from(i) * 2.0,
            rng.random_range(-3.0..3.0),
        );
        (at, rng.random_range(0.3..0.8))
    };
    spawn_cube(world, at, half, format!("Cube {i}"));
}

/// Adds a wooden cube of half side `half` at `at`, turned and coloured at random.
pub(crate) fn spawn_cube(world: &mut World, at: Vec3, half: f32, name: String) -> Entity {
    let (turn, color) = {
        let rng = &mut world.resource_mut::<DropRng>().0;
        let mut angle = || rng.random_range(0.0..std::f32::consts::TAU);
        let turn = Quat::from_euler(glam::EulerRot::XYZ, angle(), angle(), angle());
        (turn, random_color(rng, [0.3..1.0, 0.3..1.0, 0.3..1.0]))
    };
    let collider = Collider::cuboid(half, half, half)
        .with_restitution(0.3)
        .with_friction(0.5)
        .with_impact_events(IMPACT_THRESHOLD);
    let place = Transform {
        position: at,
        rotation: turn,
        scale: Vec3::ONE,
    };
    let drawn = renderable(color, Vec3::splat(half));
    spawn_dropped(world, name, WOOD, place, collider, drawn)
}

/// Adds a metal sphere of `radius` at `at`, coloured at random.
pub(crate) fn spawn_sphere(world: &mut World, at: Vec3, radius: f32, name: String) -> Entity {
    let color = {
        let rng = &mut world.resource_mut::<DropRng>().0;
        random_color(rng, [0.5..1.0, 0.2..0.5, 0.5..1.0])
    };
    let collider = Collider::sphere(radius)
        .with_restitution(0.6)
        .with_friction(0.3)
        .with_impact_events(IMPACT_THRESHOLD);
    let mut drawn = renderable(color, Vec3::splat(radius));
    drawn.mesh_type = MeshType::Sphere;
    let place = Transform::from_position(at);
    spawn_dropped(world, name, METAL, place, collider, drawn)
}

/// Adds a dynamic body of `surface` that R removes.
fn spawn_dropped(
    world: &mut World,
    name: String,
    surface: &str,
    place: Transform,
    collider: Collider,
    drawn: PhysicsRenderable,
) -> Entity {
    world.spawn((
        Name::new(name),
        Dropped,
        Surface::new(surface),
        place,
        GlobalTransform::default(),
        RigidBodyType::Dynamic,
        collider,
        Velocity::default(),
        drawn,
    ))
}

/// A colour with each of red, green and blue drawn from its range.
fn random_color(rng: &mut StdRng, [r, g, b]: [std::ops::Range<f32>; 3]) -> [f32; 4] {
    [
        rng.random_range(r),
        rng.random_range(g),
        rng.random_range(b),
        1.0,
    ]
}

/// How a box of `half_extents` is drawn in `color`.
fn renderable(color: [f32; 4], half_extents: Vec3) -> PhysicsRenderable {
    PhysicsRenderable {
        color,
        half_extents,
        mesh_type: MeshType::Cube,
    }
}
