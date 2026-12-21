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
            || target.rotation != body.position().rotation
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
        let deck = support.and_then(|h| Deck::at(queries, h));
        let Some(deck) = deck.filter(|_| before.grounded && rise == 0.0) else {
            let (moved, ground) = self.travel(queries, body, (walk, rise), before, sweep);
            let landing = ground.and_then(|g| self.landing(queries, body, moved, g));
            return (moved, landing);
        };

        // Even a stopped kinematic support can give repeated hits at time
        // zero. It must not also contribute the library's kinematic friction.
        let obstacles = queries.with_filter(queries.filter.exclude_collider(deck.handle));
        let desired = (walk + deck.delta, rise);
        let (moved, other) = self.travel(&obstacles, body, desired, before, sweep);
        let reach = self.controller.snap_to_ground.max(super::GROUND_REACH);
        let on_deck = deck.under(queries, body, moved, self.skin(), reach);
        let ground = match (on_deck, other) {
            (Some(a), Some(b)) if b.distance < a.distance - SETTLED => Some(b),
            (deck, other) => deck.or(other),
        };
        (moved, ground)
    }

    /// The landing step has no carry. It must still end on the new top,
    /// even when the lift rose while the character was falling.
    fn landing(
        &self,
        queries: &QueryPipeline,
        body: &Body,
        moved: Vector,
        ground: Ground,
    ) -> Option<Ground> {
        let Some(deck) = Deck::at(queries, ground.collider) else {
            return Some(ground);
        };
        let lift = deck.delta.y.max(0.0);
        let above = moved + lift * Vector::Y;
        let reach = ground.distance.max(0.0) + deck.delta.y.abs() + super::GROUND_REACH;
        let mut found = deck.under(queries, body, above, self.skin(), reach)?;
        found.distance -= lift;
        Some(found)
    }
}
