//! The search ends with the right answer at any height (REQ-PHYS-022, criterion 4; issue
//! #1405): the measure is asked through the queries of a world, over level ground whose
//! distance is known, at the origin, 200 m and 1 km up, and where the top of the ground is
//! 200 m from the centre of its collider.

use super::*;
use crate::rapier::pipeline::QueryFilter;
use crate::world::PhysicsWorld;

/// A world with one collider that its queries see.
fn world_with(collider: Collider) -> (PhysicsWorld, ColliderHandle) {
    let mut world = PhysicsWorld::new();
    let handle = world.colliders.insert(collider);
    let PhysicsWorld {
        physics_pipeline,
        integration_parameters,
        island_manager,
        broad_phase,
        narrow_phase,
        bodies,
        colliders,
        impulse_joints,
        multibody_joints,
        soft_bodies,
        ccd_solver,
        ..
    } = &mut world;
    // The queries learn of a collider in a step.
    physics_pipeline.step(
        Vec3::ZERO,
        integration_parameters,
        island_manager,
        broad_phase,
        narrow_phase,
        bodies,
        colliders,
        impulse_joints,
        multibody_joints,
        soft_bodies,
        ccd_solver,
        &(),
        &(),
    );
    (world, handle)
}

/// Level grounds with their top at `top`: a box of 2 m, a box of 400 m whose top is 200 m
/// from its centre, and a mesh whose triangles have the height in their own coordinates.
fn level_grounds(top: f32) -> [(&'static str, Collider); 3] {
    let cuboid = |half: f32| {
        ColliderBuilder::cuboid(3.0, half, 3.0)
            .translation(Vec3::new(0.0, top - half, 0.0))
            .build()
    };
    let mut triangles = Triangles::default();
    let corner = |x: f32, z: f32| Vec3::new(x, top, z);
    triangles.add([corner(-3.0, -3.0), corner(-3.0, 3.0), corner(3.0, -3.0)]);
    triangles.add([corner(3.0, -3.0), corner(-3.0, 3.0), corner(3.0, 3.0)]);
    [
        ("a box", cuboid(1.0)),
        ("a box of 400 m", cuboid(200.0)),
        ("a mesh", triangles.collider(Pose::IDENTITY)),
    ]
}

/// How far, in spacings of `f32` at the height `top`, the measure is from what is known
/// for a shape whose bottom is `over` metres over level ground at `top`.
fn off(
    queries: &QueryPipeline,
    handle: ColliderHandle,
    (shape, bottom): (&dyn Shape, f32),
    (top, over): (f32, f32),
) -> Option<f32> {
    let pose = Pose::from_translation(Vec3::new(0.3, top + bottom + over, -0.2));
    let probe = Probe {
        shape,
        pose: &pose,
        skin: SKIN,
        reach: REACH,
    };
    // The place is a number of `f32`: the gap is what it really has.
    let gap = f64::from(pose.translation.y) - f64::from(bottom) - f64::from(top);
    let known = (gap - f64::from(SKIN)) as f32;
    let found = probe.lowest(queries, (handle, 0.0), |_| true)?;
    Some((found.distance - known).abs() / (f32::EPSILON * top.max(1.0)))
}

/// The largest difference, in spacings of `f32` at the height, between what the measure
/// answers over a level ground at `top` and what is known.
fn worst_over(top: f32) -> f32 {
    let mut worst = 0.0_f32;
    for (ground, collider) in level_grounds(top) {
        let (world, handle) = world_with(collider);
        let queries = world.broad_phase.as_query_pipeline(
            world.narrow_phase.query_dispatcher(),
            &world.bodies,
            &world.colliders,
            QueryFilter::default(),
        );
        for (name, shape, bottom) in &shapes() {
            // In its skin, at rest, a little over it, and in a fall.
            for over in [0.01_f32, 0.02, 0.05, 0.3] {
                let off = off(&queries, handle, (shape.as_ref(), *bottom), (top, over));
                let case = format!("a {name} {over} m over {ground} at {top} m");
                let off = off.unwrap_or_else(|| panic!("no answer for {case}"));
                assert!(off <= 4.0, "{case}: off by {off} spacings");
                worst = worst.max(off);
            }
        }
    }
    worst
}

// REQ-PHYS-022, criterion 4
#[test]
fn req_phys_022_the_measure_answers_within_a_few_spacings_at_any_height() {
    for top in [0.0_f32, 200.0, 1000.0] {
        let worst = worst_over(top);
        println!("at {top} m the answer is off by {worst} spacings at the most");
    }
}
