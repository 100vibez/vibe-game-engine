//! How many colliders a query tests: those near its path, not every one in the world
//! (REQ-PHYS-019, criteria 1 and 2).
//!
//! The library calls the filter of a query once for each collider whose box the query
//! reaches in the tree, before it tests the shape. The tests count these calls.

use std::cell::Cell;

use glam::{Quat, Vec3};
use vibe_core::ecs::Entity;
use vibe_core::{App, Clock, CorePlugin, FixedTime, Transform};

use super::{library_filter, pose, LibraryCollider, QueryFilter};
use crate::components::{Collider, ColliderShape};
use crate::plugin::PhysicsPlugin;
use crate::world::PhysicsWorld;

/// The distance between two boxes of the grid of far colliders.
const SPACING: f32 = 3.0;

/// An app with a box at the origin and `side` × `side` boxes around it, minus the one at
/// the origin, after one step. The target is the box at the origin.
fn world_with_far_boxes(side: i32) -> (App, Entity) {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(PhysicsPlugin);
    let world = app.world_mut();
    let target = world.spawn((
        Transform::from_xyz(0.0, 0.0, 0.0),
        Collider::cuboid(0.5, 0.5, 0.5),
    ));
    let half = side / 2;
    for x in -half..side - half {
        for z in -half..side - half {
            if x == 0 && z == 0 {
                continue;
            }
            let (x, z) = (x as f32 * SPACING, z as f32 * SPACING);
            world.spawn((
                Transform::from_xyz(x, 0.0, z),
                Collider::cuboid(0.5, 0.5, 0.5),
            ));
        }
    }
    let step = app.world().resource::<FixedTime>().step();
    app.world_mut().resource_mut::<Clock>().set_frame(step);
    app.update();
    (app, target)
}

/// The hit of a ray straight down onto the target, and how many colliders it tested.
fn ray_down(physics: &PhysicsWorld) -> (Option<Entity>, usize) {
    let tested = Cell::new(0);
    let filter = QueryFilter::default();
    let counts = |handle, collider: &LibraryCollider| {
        tested.set(tested.get() + 1);
        physics.admits(&filter, &[], handle, collider)
    };
    let from = Vec3::new(0.0, 10.0, 0.0);
    let library = library_filter(&filter, &counts);
    let hit = physics.first_on_ray(from, Vec3::NEG_Y, 100.0, true, library);
    (hit.map(|hit| hit.entity), tested.get())
}

/// The hit of a sphere moved straight down onto the target, and how many colliders it
/// tested.
fn sphere_down(physics: &PhysicsWorld) -> (Option<Entity>, usize) {
    let tested = Cell::new(0);
    let filter = QueryFilter::default();
    let counts = |handle, collider: &LibraryCollider| {
        tested.set(tested.get() + 1);
        physics.admits(&filter, &[], handle, collider)
    };
    let sphere = crate::shape::build(&ColliderShape::sphere(0.5), Vec3::ONE);
    let sphere = sphere.expect("a sphere can be built");
    let start = pose(Vec3::new(0.0, 10.0, 0.0), Quat::IDENTITY);
    let library = library_filter(&filter, &counts);
    let hit = physics.first_touched(&*sphere, &start, Vec3::NEG_Y, 100.0, library);
    (hit.map(|hit| hit.entity), tested.get())
}

#[test]
#[cfg_attr(miri, ignore = "builds ten thousand colliders")]
fn req_phys_019_a_ray_tests_the_colliders_near_it_and_not_the_others() {
    let mut tested = Vec::new();
    for side in [10, 100] {
        let (app, target) = world_with_far_boxes(side);
        let physics = app.world().resource::<PhysicsWorld>();
        assert_eq!(physics.colliders().len(), (side * side) as usize);
        let (hit, count) = ray_down(physics);
        assert_eq!(hit, Some(target), "{side}");
        tested.push(count);
    }
    // 100 and 10 000 colliders: the ray reaches the box of the target and no other.
    assert_eq!(tested, vec![1, 1]);
}

#[test]
#[cfg_attr(miri, ignore = "builds ten thousand colliders")]
fn req_phys_019_a_shape_cast_tests_the_colliders_near_it_and_not_the_others() {
    let mut tested = Vec::new();
    for side in [10, 100] {
        let (app, target) = world_with_far_boxes(side);
        let physics = app.world().resource::<PhysicsWorld>();
        let (hit, count) = sphere_down(physics);
        assert_eq!(hit, Some(target), "{side}");
        tested.push(count);
    }
    assert_eq!(tested, vec![1, 1]);
}
