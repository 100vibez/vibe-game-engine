//! Which part of the world can carry a wheel (REQ-PHYS-042, issue #1712).
//!
//! The ball of a wheel is cast against each part by itself: each collider, and each
//! triangle of a mesh. A part that cannot carry the wheel is passed, and the ball goes on
//! down to the next. So a wall that the ball is in, or only touches, hides no ground from
//! the wheel, and what is refused here is left to the collider of the body.
//!
//! A part carries the wheel when the direction from the touched point to the middle of the
//! ball is ground, and, for a triangle, when its face is ground too and looks toward the
//! ball.

use crate::rapier::geometry::{Aabb, Ball, Collider as LibraryCollider, Shape};
use crate::rapier::math::{Pose, Vector};
use crate::rapier::parry::query::{QueryDispatcher, ShapeCastHit, ShapeCastOptions};
use crate::rapier::pipeline::QueryFilter as LibraryFilter;
use glam::Vec3;
use vibe_core::ecs::Entity;

use super::math::sin_cos;
use crate::world::PhysicsWorld;

/// Over how many degrees before the steepest ground the load of a wheel falls to nothing.
pub(super) const FADE: f32 = 3.0;

/// How steep ground may be for a wheel.
pub(super) struct Steepest {
    /// The cosine of the steepest ground: a face at it or beyond carries nothing.
    least: f32,
    /// The cosine of ground [`FADE`] degrees less steep: from there on a face carries the
    /// whole load.
    whole: f32,
}

impl Steepest {
    /// For ground no steeper than `degrees`.
    pub(super) fn new(degrees: f32) -> Self {
        let (_, least) = sin_cos(degrees.to_radians());
        let (_, whole) = sin_cos((degrees - FADE).max(0.0).to_radians());
        Self { least, whole }
    }

    /// What part of its load a wheel has on a face whose normal has this cosine with up:
    /// one, and less over the last [`FADE`] degrees, down to nothing at the steepest ground.
    /// A face that rounding takes in one step and refuses in the next carries next to
    /// nothing either way.
    fn weight(&self, cosine: f32) -> f32 {
        if cosine >= self.whole {
            return 1.0;
        }
        let over = (cosine - self.least).max(0.0);
        (over / (self.whole - self.least)).min(1.0)
    }
}

/// The part that carries a wheel.
pub(super) struct Carried {
    /// The entity of the collider.
    pub entity: Entity,
    /// How far the ball went down to it, in m.
    pub distance: f32,
    /// Where the ball touches it, in the world.
    pub point: Vec3,
    /// The direction from there to the middle of the ball, in the world.
    pub normal: Vec3,
    /// What part of its load the wheel has on it, above zero.
    pub weight: f32,
}

/// The cast of the ball of a wheel, in the frame of one collider.
struct Down<'a> {
    ball: &'a Ball,
    /// Where the ball starts, and the way it goes, of length one.
    start: Pose,
    down: Vector,
    /// How far it goes, in m.
    reach: f32,
    steepest: &'a Steepest,
}

impl Down<'_> {
    /// The touch of the ball with one part at `pose`, if the part can carry the wheel: how
    /// far down, where and in which direction, in the frame of the collider, and the weight.
    fn on(&self, part: &dyn Shape, pose: Option<&Pose>) -> Option<(f32, Vector, Vector, f32)> {
        let start = pose.map_or(self.start, |pose| pose.inv_mul(&self.start));
        let turn = |way: Vector| pose.map_or(way, |pose| pose.rotation.inverse() * way);
        let options = ShapeCastOptions {
            max_time_of_impact: self.reach,
            target_distance: 0.0,
            stop_at_penetration: true,
            compute_impact_geometry_on_penetration: true,
        };
        let cast =
            crate::cast::DISPATCHER.cast_shapes(&start, turn(self.down), part, self.ball, options);
        let hit = cast.ok()??;
        let up = turn(-self.down);
        let weight = self
            .steepest
            .weight(hit.normal1.dot(up))
            .min(self.face(part, &hit, up)?);
        if weight <= 0.0 {
            return None;
        }
        let back = |way: Vector| pose.map_or(way, |pose| pose.rotation * way);
        let point = pose.map_or(hit.witness1, |pose| pose * hit.witness1);
        Some((hit.time_of_impact, point, back(hit.normal1), weight))
    }

    /// What part of its load a wheel has on `part` by the face that it touches, with `up`
    /// in the frame of the part. A triangle answers with its own normal, whatever the
    /// direction from the touched point to the ball is: the edge of a wall is no ground. It
    /// answers `None` when its front looks away from the ball. A box, a hull and a round
    /// shape have no face apart from that direction, and answer with the whole load.
    fn face(&self, part: &dyn Shape, hit: &ShapeCastHit, up: Vector) -> Option<f32> {
        let Some(triangle) = part.as_triangle() else {
            return Some(1.0);
        };
        let face = triangle.normal()?;
        (face.dot(hit.normal1) > 0.0).then(|| self.steepest.weight(face.dot(up)))
    }
}

/// The first part that carries a ball of `radius` on its way from `top` down along `-up`,
/// no further than `reach`, among the colliders that `filter` admits. Of two parts met at
/// the same place the one that carries more.
pub(super) fn first_carrying(
    world: &PhysicsWorld,
    filter: LibraryFilter<'_>,
    (top, up): (Vec3, Vec3),
    (radius, reach): (f32, f32),
    steepest: &Steepest,
) -> Option<Carried> {
    let ball = Ball::new(radius);
    // Made as the cast of the world makes it, to the last digit.
    let way = (-up).try_normalize()?;
    let bottom = top - up * reach;
    let around = Vec3::splat(radius * 1.01 + 0.001);
    let swept = Aabb::new(top.min(bottom) - around, top.max(bottom) + around);
    let pipeline = world.pipeline(filter);
    let mut best: Option<Carried> = None;
    for (handle, collider) in pipeline.intersect_aabb_conservative(swept) {
        let Some(entity) = world.collider_entity(handle) else {
            continue;
        };
        let place = collider.position();
        let down = Down {
            ball: &ball,
            start: place.inv_mul(&Pose::from_translation(top)),
            down: place.rotation.inverse() * way,
            reach,
            steepest,
        };
        let Some((distance, point, normal, weight)) = first_of(collider, &down, &swept) else {
            continue;
        };
        let better = best.as_ref().is_none_or(|best| {
            distance < best.distance || (distance == best.distance && weight > best.weight)
        });
        if better {
            best = Some(Carried {
                entity,
                distance,
                point: place * point,
                normal: place.rotation * normal,
                weight,
            });
        }
    }
    best
}

/// The first part of one collider that carries the ball, in the frame of the collider.
fn first_of(
    collider: &LibraryCollider,
    down: &Down<'_>,
    swept: &Aabb,
) -> Option<(f32, Vector, Vector, f32)> {
    let shape = collider.shape();
    let Some(parts) = shape.as_composite_shape() else {
        return down.on(shape, None);
    };
    let near = swept.transform_by(&collider.position().inverse());
    let mut best: Option<(f32, Vector, Vector, f32)> = None;
    for part in parts.bvh().intersect_aabb(&near) {
        parts.map_part_at(part, &mut |pose, part, _| {
            let Some(found) = down.on(part, pose) else {
                return;
            };
            let better =
                best.is_none_or(|best| found.0 < best.0 || (found.0 == best.0 && found.3 > best.3));
            if better {
                best = Some(found);
            }
        });
    }
    best
}
