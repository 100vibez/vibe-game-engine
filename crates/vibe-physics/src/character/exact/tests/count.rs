//! How many searches of closest points the ground on a dense mesh costs (REQ-PHYS-022,
//! criterion 4; issue #1405). A count does not change with the load of the computer, as a
//! time does.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::rapier::math::Real;
use crate::rapier::parry::query::{
    Contact, NonlinearRigidMotion, ShapeCastHit, ShapeCastOptions, ShapeDistance,
    ShapeIntersection, Unsupported,
};

/// The dispatcher of the library, with a count of the searches of closest points.
#[derive(Default)]
struct Counting(AtomicUsize);

impl QueryDispatcher for Counting {
    fn intersection_test(
        &self,
        between: &Pose,
        one: &dyn Shape,
        other: &dyn Shape,
    ) -> Result<ShapeIntersection, Unsupported> {
        DefaultQueryDispatcher.intersection_test(between, one, other)
    }

    fn distance(
        &self,
        between: &Pose,
        one: &dyn Shape,
        other: &dyn Shape,
    ) -> Result<ShapeDistance, Unsupported> {
        DefaultQueryDispatcher.distance(between, one, other)
    }

    fn contact(
        &self,
        between: &Pose,
        one: &dyn Shape,
        other: &dyn Shape,
        prediction: Real,
    ) -> Result<Option<Contact>, Unsupported> {
        DefaultQueryDispatcher.contact(between, one, other, prediction)
    }

    fn closest_points(
        &self,
        between: &Pose,
        one: &dyn Shape,
        other: &dyn Shape,
        most: Real,
    ) -> Result<ClosestPoints, Unsupported> {
        self.0.fetch_add(1, Ordering::Relaxed);
        DefaultQueryDispatcher.closest_points(between, one, other, most)
    }

    fn cast_shapes(
        &self,
        between: &Pose,
        velocity: Vector,
        one: &dyn Shape,
        other: &dyn Shape,
        options: ShapeCastOptions,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        DefaultQueryDispatcher.cast_shapes(between, velocity, one, other, options)
    }

    fn cast_shapes_nonlinear(
        &self,
        motion: &NonlinearRigidMotion,
        one: &dyn Shape,
        other_motion: &NonlinearRigidMotion,
        other: &dyn Shape,
        start: Real,
        end: Real,
        stop_at_penetration: bool,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        DefaultQueryDispatcher.cast_shapes_nonlinear(
            motion,
            one,
            other_motion,
            other,
            start,
            end,
            stop_at_penetration,
        )
    }
}

/// A mesh of 40 × 40 squares of `size` metres, tilted by `degrees` about Z.
fn squares(size: f32, degrees: f32) -> Collider {
    let mut triangles = Triangles::default();
    for index in 0..40 * 40 {
        let (x, z) = (
            ((index % 40) as f32 - 20.0) * size,
            ((index / 40) as f32 - 20.0) * size,
        );
        let corner = |right: f32, back: f32| Vec3::new(x + right, 0.0, z + back);
        triangles.add([corner(0.0, 0.0), corner(0.0, size), corner(size, 0.0)]);
        triangles.add([corner(size, 0.0), corner(0.0, size), corner(size, size)]);
    }
    let tilt = Quat::from_rotation_z(degrees.to_radians());
    triangles.collider(Pose::from_parts(Vec3::ZERO, tilt))
}

/// What the ground under shapes on a mesh costs, as means over 25 places.
#[derive(Default)]
struct Cost {
    /// The triangles near the shape on its way down.
    near: f32,
    /// The searches of closest points of the measure.
    searches: f32,
    /// The searches of closest points when every near triangle is measured.
    of_every: f32,
}

/// How far down the ground of a mesh is under a shape at `pose`, with the triangles near
/// it, the searches of closest points that the measure asked for, and the searches that a
/// measure of every near triangle asks for.
fn counted(shape: &dyn Shape, pose: &Pose, collider: &Collider) -> (f32, [usize; 3]) {
    let parts = collider.shape().as_composite_shape().expect("a mesh");
    let probe = Probe {
        shape,
        pose,
        skin: SKIN,
        reach: REACH,
    };
    let counting = Counting::default();
    let found = probe.onto(&counting, ColliderHandle::invalid(), collider);
    let searches = counting.0.swap(0, Ordering::Relaxed);
    let near = NEAR.with_borrow(Vec::clone);
    for &(_, part) in &near {
        parts.map_part_at(part, &mut |_, part, _| {
            let pair = Pair::new(&probe, collider.position(), part);
            pair.ground(&counting, ColliderHandle::invalid());
        });
    }
    let of_every = counting.0.load(Ordering::Relaxed);
    let found = known(found).expect("a ground under the shape");
    (found.distance, [near.len(), searches, of_every])
}

/// The cost for a shape that is `over` metres over its rest on a mesh of squares of `size`
/// metres tilted by `degrees`. The places are around a corner of the squares.
fn cost(shape: &dyn Shape, (size, degrees): (f32, f32), over: f32) -> Cost {
    let collider = squares(size, degrees);
    let slope = degrees.to_radians().tan();
    let mut cost = Cost::default();
    for index in 0..25 {
        let (x, z) = (
            (index % 5) as f32 * 0.137 - 0.3,
            (index / 5) as f32 * 0.137 - 0.3,
        );
        // Where the shape rests is found from over the mesh first.
        let above = Vec3::new(x, x * slope + 1.5, z);
        let (down, _) = counted(shape, &Pose::from_translation(above), &collider);
        let pose = Pose::from_translation(above - Vec3::Y * (down - over));
        let (_, [near, searches, of_every]) = counted(shape, &pose, &collider);
        cost.near += near as f32 / 25.0;
        cost.searches += searches as f32 / 25.0;
        cost.of_every += of_every as f32 / 25.0;
    }
    cost
}

// REQ-PHYS-022, criterion 4
#[test]
fn req_phys_022_on_a_dense_mesh_few_of_the_near_triangles_are_searched() {
    for (name, shape, _) in &shapes() {
        for (degrees, over) in [(0.0_f32, 0.0_f32), (0.0, 0.3), (20.0, 0.0), (20.0, 0.3)] {
            let cost = cost(shape.as_ref(), (0.1, degrees), over);
            let Cost {
                near,
                searches,
                of_every,
            } = cost;
            println!(
                "a {name} {over} m over its rest on squares of 10 cm tilted by {degrees} degrees: \
                 {near} triangles near, {searches} searches, {of_every} for every near triangle"
            );
            // At rest few triangles can be the ground. In a fall, and most on a slope, the
            // boxes around the triangles say less.
            let least = if over == 0.0 { 8.0 } else { 3.0 };
            assert!(
                searches * least <= of_every,
                "a {name} at {degrees} degrees, {over} m over its rest"
            );
        }
    }
}

// REQ-PHYS-022, criterion 4; issue #1418. The triangles have far corners for a character, so the
// library searches pieces of them where no plane answers.
#[test]
fn req_phys_022_on_a_slope_of_large_triangles_few_searches_are_asked_for() {
    for (name, shape, _) in &shapes() {
        for over in [0.0, 0.3] {
            let Cost { near, searches, .. } = cost(shape.as_ref(), (5.0, 20.0), over);
            println!(
                "a {name} {over} m over its rest on squares of 5 m tilted by 20 degrees: \
                 {near} triangles near, {searches} searches"
            );
            assert!(searches <= 20.0, "a {name}, {over} m over its rest");
        }
    }
}
