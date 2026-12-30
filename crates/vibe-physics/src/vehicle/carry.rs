//! Which part of the world can carry a wheel (REQ-PHYS-042, issue #1712).
//!
//! The ball of a wheel is cast against each part by itself: each collider, and each
//! triangle of a mesh or of a grid of heights. A part that cannot carry the wheel is
//! passed, and the ball goes on down to the next. So a wall that the ball is in, or only
//! touches, hides no ground from the wheel, and what is refused here is left to the
//! collider of the body.
//!
//! A part carries the wheel when the direction from the touched point to the middle of the
//! ball is ground, and, for a triangle, when its face is ground too and looks toward the
//! ball.
//!
//! A part within [`FADE`] degrees of the steepest ground carries only a part of the load of
//! the wheel, and what it does not carry is left to the next part on the way of the ball.
//! So a wheel goes from a bank to the road under it without a jump, as the bank gets too
//! steep to be ground.

use crate::rapier::geometry::{Aabb, Ball, Collider as LibraryCollider, Shape};
use crate::rapier::math::{Pose, Vector};
use crate::rapier::parry::query::{QueryDispatcher, ShapeCastHit, ShapeCastOptions};
use crate::rapier::pipeline::QueryFilter as LibraryFilter;
use glam::Vec3;
use std::cmp::Ordering;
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
    ///
    /// A steepest ground of less than [`FADE`] degrees has a fade that begins at level
    /// ground. One so near to level that its cosine is one has no fade: level ground
    /// carries the whole load, and nothing else carries any.
    fn weight(&self, cosine: f32) -> f32 {
        if cosine >= self.whole {
            return 1.0;
        }
        if cosine <= self.least {
            return 0.0;
        }
        (cosine - self.least) / (self.whole - self.least)
    }
}

/// A part that carries a wheel, or a part of its load.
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

/// A part that carries the ball, with the collider that it is of.
struct Part {
    met: Met,
    entity: Entity,
    /// Where the collider is.
    place: Pose,
}

/// The parts that can carry the ball of one wheel, as the search finds them.
#[derive(Default)]
struct Parts {
    /// The first of those that carry the whole load.
    whole: Option<Part>,
    /// Those that carry less: faces within [`FADE`] degrees of the steepest ground.
    fading: Vec<Part>,
}

impl Parts {
    /// Keeps a part that the search found.
    fn take(&mut self, part: Part) {
        if part.met.weight < 1.0 {
            self.fading.push(part);
        } else if self
            .whole
            .as_ref()
            .is_none_or(|whole| part.met.is_before(&whole.met))
        {
            self.whole = Some(part);
        }
    }

    /// Gives each part what it carries of the load of the wheel, in the order in which the
    /// ball meets them. A part that fades carries its weight, less what the parts before it
    /// carry already: the triangles of one bank carry together what one of them would. The
    /// first part that carries the whole load carries all that is left, and what the ball
    /// would meet after it carries nothing.
    fn share_out(mut self, carried: &mut Vec<Carried>) {
        let whole = self.whole.as_ref();
        self.fading
            .retain(|part| whole.is_none_or(|whole| part.met.is_before(&whole.met)));
        self.fading.sort_by(|one, other| one.met.order(&other.met));
        let mut given = 0.0_f32;
        for part in self.fading.iter().chain(&self.whole) {
            let weight = part.met.weight - given;
            if weight <= 0.0 {
                continue;
            }
            given = part.met.weight;
            carried.push(Carried {
                entity: part.entity,
                distance: part.met.distance,
                point: part.place * part.met.point,
                normal: part.place.rotation * part.met.normal,
                weight,
            });
        }
    }
}

/// A part that carries the ball, in the frame of its collider.
#[derive(Clone, Copy)]
struct Met {
    /// How far down the ball went to it, in m.
    distance: f32,
    /// How far the touched point is from the middle of the ball: its radius, and less when
    /// the ball began in the part.
    gap: f32,
    point: Vector,
    normal: Vector,
    weight: f32,
}

impl Met {
    /// Whether this part is the ground and not `other`: the one that the ball meets first.
    /// A ball that begins in several parts has met them all at once; then the one that it
    /// is deepest in, which on level triangles is the one under its middle and not the edge
    /// of one beside it. Of two that are the same in that, the one that carries more.
    fn is_before(&self, other: &Met) -> bool {
        let this = (self.distance, self.gap, -self.weight);
        this < (other.distance, other.gap, -other.weight)
    }

    /// The order of two parts on the way of the ball.
    fn order(&self, other: &Met) -> Ordering {
        if self.is_before(other) {
            Ordering::Less
        } else if other.is_before(self) {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    }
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
    /// The touch of the ball with one part at `pose`, if the part can carry the wheel.
    fn on(&self, part: &dyn Shape, pose: Option<&Pose>) -> Option<Met> {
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
        let began_in_it = hit.time_of_impact <= 0.0;
        Some(Met {
            distance: hit.time_of_impact,
            gap: if began_in_it {
                (start.translation - hit.witness1).length()
            } else {
                self.ball.radius
            },
            point: pose.map_or(hit.witness1, |pose| pose * hit.witness1),
            normal: back(hit.normal1),
            weight,
        })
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

/// Finds what carries a ball of `radius` on its way from `top` down along `-up`, no further
/// than `reach`, among the colliders that `filter` admits, and writes it to `carried`: the
/// first part that the ball meets, and when that one fades, the parts after it that carry
/// the rest. Of two parts met at the same place the one that carries more is the first.
pub(super) fn carrying(
    world: &PhysicsWorld,
    filter: LibraryFilter<'_>,
    (top, up): (Vec3, Vec3),
    (radius, reach): (f32, f32),
    steepest: &Steepest,
    carried: &mut Vec<Carried>,
) {
    carried.clear();
    let ball = Ball::new(radius);
    // Made as the cast of the world makes it, to the last digit.
    let Some(way) = (-up).try_normalize() else {
        return;
    };
    let bottom = top - up * reach;
    let around = Vec3::splat(radius * 1.01 + 0.001);
    let swept = Aabb::new(top.min(bottom) - around, top.max(bottom) + around);
    let pipeline = world.pipeline(filter);
    let mut parts = Parts::default();
    for (handle, collider) in pipeline.intersect_aabb_conservative(swept) {
        let Some(entity) = world.collider_entity(handle) else {
            continue;
        };
        let place = *collider.position();
        let down = Down {
            ball: &ball,
            start: place.inv_mul(&Pose::from_translation(top)),
            down: place.rotation.inverse() * way,
            reach,
            steepest,
        };
        each_part(collider, &down, &swept, &mut |met| {
            parts.take(Part { met, entity, place });
        });
    }
    parts.share_out(carried);
}

/// Gives `take` each part of one collider that can carry the ball, in the frame of the
/// collider.
fn each_part(collider: &LibraryCollider, down: &Down<'_>, swept: &Aabb, take: &mut dyn FnMut(Met)) {
    let shape = collider.shape();
    let near = swept.transform_by(&collider.position().inverse());
    // The library does not give a grid of heights as a shape of parts.
    if let Some(field) = shape.as_heightfield() {
        field.map_elements_in_local_aabb(&near, &mut |_, triangle| {
            if let Some(met) = down.on(triangle, None) {
                take(met);
            }
        });
        return;
    }
    let Some(parts) = shape.as_composite_shape() else {
        if let Some(met) = down.on(shape, None) {
            take(met);
        }
        return;
    };
    for part in parts.bvh().intersect_aabb(&near) {
        parts.map_part_at(part, &mut |pose, part, _| {
            if let Some(met) = down.on(part, pose) {
                take(met);
            }
        });
    }
}
