//! A translating deck in the 3D controller (REQ-PHYS-033, ADR-0025).
//!
//! The query tree still holds the old deck. Sweep the combined move against
//! obstacles in world space, then test support in the deck's frame.

use crate::rapier::geometry::ColliderHandle;

use super::{
    ground_under, Body, CharacterCollision, CharacterState, Ground, KinematicCharacterController,
    LibraryBodyType, PhysicsWorld, QueryPipeline, Step, Vector, SETTLED,
};

struct Deck {
    handle: ColliderHandle,
    delta: Vector,
}

impl Deck {
    fn at(queries: &QueryPipeline, handle: ColliderHandle) -> Option<Self> {
        let collider = queries.colliders.get(handle)?;
        let body = queries.bodies.get(collider.parent()?)?;
        let target = body.next_position();
        if body.body_type() != LibraryBodyType::KinematicPositionBased
            || !target.rotation.abs_diff_eq(body.position().rotation, 1e-6)
            || collider.shape().as_cuboid().is_none()
            || !(collider.position().rotation * Vector::Y).abs_diff_eq(Vector::Y, 1e-5)
        {
            return None;
        }
        let delta = target.translation - body.position().translation;
        Some(Self { handle, delta })
    }

    /// Keep the query's filters. Translating the character back instead of the
    /// deck forward lets the same shape sweep and rim test see the final poses.
    fn under(
        &self,
        queries: &QueryPipeline,
        body: &Body,
        moved: Vector,
        skin: f32,
        reach: f32,
    ) -> Option<Ground> {
        let only = |handle, _: &_| handle == self.handle;
        let deck = queries.with_filter(queries.filter.predicate(&only));
        let pose = body.moved(moved - self.delta);
        let mut ground = ground_under(&deck, (body.shape.as_ref(), &pose), skin, reach)?;
        ground.point += self.delta;
        Some(ground)
    }
}

/// A missing support cannot give a ride, hold off gravity or launch a jump.
pub(super) fn supported(
    world: &PhysicsWorld,
    body: &Body,
    mut before: CharacterState,
) -> CharacterState {
    let Some(entity) = before.ground else {
        return before;
    };
    let valid = world.collider_handle(entity).is_some_and(|handle| {
        world
            .colliders
            .get(handle)
            .is_some_and(|collider| body.filter().test(&world.bodies, handle, collider))
    });
    if !valid {
        before.ground = None;
        before.grounded = false;
    }
    before
}

impl Step<'_> {
    pub(super) fn travel_3d(
        &self,
        queries: &QueryPipeline,
        body: &Body,
        (walk, rise): (Vector, f32),
        before: &CharacterState,
        support: Option<ColliderHandle>,
        sweep: (&KinematicCharacterController, &mut Vec<CharacterCollision>),
    ) -> (Vector, Option<Ground>) {
        let carry = before.grounded && rise == 0.0;
        let deck = support.and_then(|h| Deck::at(queries, h)).or_else(|| {
            // Find a landing before the sweep. Otherwise a hit can add the
            // deck's previous velocity through the library's friction.
            if rise >= 0.0 {
                return None;
            }
            let start = (body.shape.as_ref(), &body.moved(walk));
            let hit = ground_under(queries, start, self.skin(), super::GROUND_REACH - rise)?;
            // At a side the projected shape may already intersect the box.
            // Only a fall from above the top can leave it out of the sweep.
            let collider = queries.colliders.get(hit.collider)?;
            let top =
                collider.position().translation.y + collider.shape().as_cuboid()?.half_extents.y;
            if body.shape.compute_aabb(&body.start).mins.y < top - SETTLED {
                return None;
            }
            Deck::at(queries, hit.collider)
        });
        let Some(deck) = deck else {
            return self.travel(queries, body, (walk, rise), before, sweep);
        };

        // Keep a departing support out of a jump's sweep too.
        let obstacles = queries.with_filter(queries.filter.exclude_collider(deck.handle));
        let desired = if carry { walk + deck.delta } else { walk };
        let (moved, other) = self.travel(&obstacles, body, (desired, rise), before, sweep);
        let Some(reach) = self.reach(before, rise) else {
            return (moved, None);
        };
        // Start above the new top even if the free fall crosses it or the
        // lift rises. Express the distance relative to the completed move.
        let lift = if carry {
            0.0
        } else {
            (deck.delta.y - moved.y).max(0.0)
        };
        let above = moved + lift * Vector::Y;
        let mut on_deck = deck.under(queries, body, above, self.skin(), reach + lift);
        if let Some(hit) = &mut on_deck {
            hit.distance -= lift;
        }
        let ground = match (on_deck, other) {
            (Some(a), Some(b)) if b.distance < a.distance - SETTLED => Some(b),
            (deck, other) => deck.or(other),
        };
        (moved, ground)
    }
}
