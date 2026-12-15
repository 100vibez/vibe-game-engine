//! The tests of REQ-PHYS-029: colliders of the physics in 2D from the tiles of a layer, and
//! of tiles that are solid from above only (REQ-PHYS-031).
//!
//! They are tests of the library, so that the test job of every pull request runs them. The
//! tiles are put into `Assets<TileGrid>` by the test, in place of a file.

mod changes;
mod cost;
mod landing;
mod one_way;
mod order;
mod outline;

use glam::{Vec2, Vec3};
use vibe_assets::{Assets, TileGrid};
use vibe_core::components::Parent;
use vibe_core::ecs::Entity;
use vibe_core::{App, Clock, CorePlugin, FixedTime, Transform};
use vibe_physics_2d::{
    Collider, ColliderShape, LockedAxes, PhysicsConfig, PhysicsPluginWithConfig, RigidBodyType,
    Velocity,
};

use super::{TileColliders, TileCollidersPlugin};
use crate::asset_handles::TileLayerAssets;
use crate::tile_layer::TileLayer;

/// Half the width and half the height of the body that the tests move: that of the character
/// of `examples/platformer`.
const HALF: Vec2 = Vec2::new(5.0 / 16.0, 7.0 / 16.0);

/// An app with the physics in 2D, a gravity of 30 down, and the colliders of tiles.
fn app() -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    let config = PhysicsConfig::default().with_gravity(Vec2::new(0.0, -30.0));
    app.add_plugin(PhysicsPluginWithConfig::new(config));
    app.add_plugin(TileCollidersPlugin);
    app.world_mut().init_resource::<Assets<TileGrid>>();
    app
}

/// The tiles of a `.vtiles` file whose field `tiles` is `rows`.
fn grid(rows: &str) -> TileGrid {
    TileGrid::parse(&format!("tiles = '''\n{rows}\n'''")).expect("a grid")
}

/// A layer of these tiles with its upper left corner at `corner`, whose colliders have no
/// friction.
fn spawn_layer(app: &mut App, tiles: TileGrid, corner: Vec2) -> Entity {
    let map = app
        .world_mut()
        .resource_mut::<Assets<TileGrid>>()
        .add(tiles);
    app.world_mut().spawn((
        Transform::from_position(corner.extend(-2.0)),
        TileLayer::new("level.vtiles", "tiles.vsheet"),
        TileLayerAssets::of_tiles(map),
        TileColliders::default().with_friction(0.0),
    ))
}

/// Runs frames that have one fixed step each.
fn steps(app: &mut App, count: u32) {
    let step = app.world().resource::<FixedTime>().step();
    for _ in 0..count {
        app.world_mut().resource_mut::<Clock>().set_frame(step);
        app.update();
    }
}

/// A body of the size of the character, without friction, that does not turn.
fn spawn_body(app: &mut App, middle: Vec2) -> Entity {
    app.world_mut().spawn((
        Transform::from_position(middle.extend(0.0)),
        RigidBodyType::Dynamic,
        Collider::cuboid(HALF.x, HALF.y).with_friction(0.0),
        LockedAxes::rotation_locked(),
        Velocity::default(),
    ))
}

/// The middle of a body.
fn place(app: &App, body: Entity) -> Vec2 {
    let transform = app.world().get::<Transform>(body);
    transform.expect("the body is there").position.truncate()
}

/// Sets the speed of a body to the left and the right, and keeps its speed up and down.
fn push(app: &mut App, body: Entity, speed: f32) {
    let world = app.world_mut();
    let mut velocity = world.get_mut::<Velocity>(body).expect("a velocity");
    velocity.linear.x = speed;
}

/// A collider of a layer: its entity and the ends of its segments in the plane of the layer.
type Line = (Entity, Vec<(Vec2, Vec2)>);

/// The colliders of a layer, sorted by their segments.
fn colliders(app: &mut App, layer: Entity) -> Vec<Line> {
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Parent, &Collider, &Transform)>();
    let mut found: Vec<Line> = query
        .iter(world)
        .filter(|(_, parent, _, _)| parent.get() == layer)
        .map(|(entity, _, collider, transform)| {
            assert_eq!(transform.position, Vec3::ZERO);
            match &collider.shape {
                ColliderShape::Segments { segments } => {
                    let ends = segments.iter().map(|[a, b]| (*a, *b));
                    (entity, ends.collect())
                }
                other => panic!("a collider of tiles has segments, not {other:?}"),
            }
        })
        .collect();
    found.sort_by(|x, y| order(&x.1).partial_cmp(&order(&y.1)).expect("numbers"));
    found
}

/// The ends of all segments of the colliders of a layer, sorted.
fn segments(app: &mut App, layer: Entity) -> Vec<(Vec2, Vec2)> {
    let mut found: Vec<(Vec2, Vec2)> = colliders(app, layer)
        .into_iter()
        .flat_map(|(_, segments)| segments)
        .collect();
    found.sort_by(|x, y| order(&[*x]).partial_cmp(&order(&[*y])).expect("numbers"));
    found
}

/// Segments as numbers, to sort by.
fn order(segments: &[(Vec2, Vec2)]) -> Vec<f32> {
    let ends = segments.iter().flat_map(|(a, b)| [a.x, a.y, b.x, b.y]);
    ends.collect()
}
