//! Picking up, carrying, dropping and throwing, in the fixed step.
//!
//! A carried body stays dynamic: in each step it gets the velocity that brings it to the
//! place in front of the view, without gravity. So it is stopped by walls and pushes other
//! bodies, as in Half-Life 2 and Portal. It does not touch the player while it is carried.

use vibe_engine::advanced::PhysicsWorld;
use vibe_engine::ecs::EventWriter;
use vibe_engine::physics::{CollisionGroups, QueryFilter};
use vibe_engine::prelude::*;

use crate::components::{Pickup, Player, PlayerState};
use crate::player::PLAYER_GROUP;
use crate::{power, Lever, LeverUsed};

/// The highest speed, in metres per second, with which a carried body follows the view.
const MAX_CARRY_SPEED: f32 = 12.0;

/// A carried body that is farther than this from the eye, in metres, beyond the distance at
/// which it is held, is dropped: it is stuck behind something. A quick turn of the view does
/// not drop it, as it stays near the eye while it swings around.
const DROP_DISTANCE: f32 = 1.0;

/// Where the eye of a player is and where it looks, in the world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Eye {
    /// The place of the eye.
    pub origin: Vec3,
    /// The direction of the view, of length one.
    pub direction: Vec3,
}

impl Eye {
    /// The eye of a player with this transform, whose view has this transform under it.
    #[must_use]
    pub fn of(player: &Transform, view: &Transform) -> Self {
        let world = player.to_matrix() * view.to_matrix();
        let origin = world.transform_point3(Vec3::ZERO);
        let direction = world.transform_vector3(Vec3::NEG_Z).normalize_or_zero();
        Self { origin, direction }
    }
}

/// The bodies that can be carried, with what carrying changes.
type Carriable<'a> = (
    &'a Pickup,
    &'a Transform,
    &'a mut Velocity,
    &'a mut GravityScale,
    &'a mut CollisionGroups,
);

/// Does the use or the throw that a player asked for: drops or throws what it carries, or
/// uses the nearest lever, switch or pickup in reach.
pub(crate) fn use_things(
    mode: Res<crate::mode::Mode>,
    physics: Res<PhysicsWorld>,
    mut players: Query<(Entity, &Player, &mut PlayerState, &Transform)>,
    views: Query<&Transform, (With<Camera>, Without<Player>, Without<Pickup>)>,
    mut pickups: Query<Carriable<'static>, Without<Player>>,
    mut levers: Query<&mut Lever>,
    places: Query<(&Transform, Option<&Parent>)>,
    mut used: EventWriter<LeverUsed>,
    mut switches: Query<&mut crate::LastSwitch>,
) {
    if !mode.plays() {
        return;
    }
    for (entity, player, mut state, transform) in players.iter_mut() {
        let (wants_use, wants_throw) = (state.wants_use, state.wants_throw);
        state.wants_use = false;
        state.wants_throw = false;
        let Some(eye) = eye_of(&state, transform, &views) else {
            continue;
        };
        if let Some(carried) = state.carrying {
            let throw = wants_throw.then_some(eye.direction * player.throw_speed);
            if wants_use || wants_throw {
                release(&mut pickups, carried, throw);
                state.carrying = None;
            }
            continue;
        }
        if !wants_use {
            continue;
        }
        let filter = QueryFilter::new().excluding(entity).without_sensors();
        let hit = physics.ray_cast_filtered(eye.origin, eye.direction, player.reach, true, &filter);
        let Some(hit) = hit else { continue };
        if let Some(mut switch) = switches.get_mut(hit.entity) {
            switch.pressed = true;
        } else if let Some(mut lever) = levers.get_mut(hit.entity) {
            if !lever.powered {
                lever.powered = true;
                used.send(LeverUsed {
                    entity: hit.entity,
                    position: power::position(hit.entity, &places),
                });
            }
        } else if pickups.get(hit.entity).is_some() {
            hold(&mut pickups, hit.entity);
            state.carrying = Some(hit.entity);
        }
    }
}

/// Moves each carried body toward the place in front of its player's view. A body that is
/// gone or stuck is dropped.
pub(crate) fn carry(
    mode: Res<crate::mode::Mode>,
    time: Res<Time>,
    mut players: Query<(&mut PlayerState, &Transform), With<Player>>,
    views: Query<&Transform, (With<Camera>, Without<Player>, Without<Pickup>)>,
    mut pickups: Query<Carriable<'static>, Without<Player>>,
) {
    if !mode.plays() {
        return;
    }
    let step = time.delta_secs();
    if step <= 0.0 {
        return;
    }
    for (mut state, transform) in players.iter_mut() {
        let Some(carried) = state.carrying else {
            continue;
        };
        let eye = eye_of(&state, transform, &views);
        let Some((eye, (pickup, body, mut velocity, _, _))) = eye.zip(pickups.get_mut(carried))
        else {
            state.carrying = None;
            continue;
        };
        let to_hold = eye.origin + eye.direction * pickup.hold_distance - body.position;
        if body.position.distance(eye.origin) > pickup.hold_distance + DROP_DISTANCE {
            release(&mut pickups, carried, None);
            state.carrying = None;
            continue;
        }
        velocity.linear = (to_hold / step).clamp_length_max(MAX_CARRY_SPEED);
        velocity.angular = Vec3::ZERO;
    }
}

/// The eye of a player, when it has a view.
fn eye_of(
    state: &PlayerState,
    player: &Transform,
    views: &Query<&Transform, (With<Camera>, Without<Player>, Without<Pickup>)>,
) -> Option<Eye> {
    let view = views.get(state.view?)?;
    Some(Eye::of(player, view))
}

/// Takes a body out of gravity and out of the way of the player.
fn hold(pickups: &mut Query<Carriable<'static>, Without<Player>>, body: Entity) {
    let Some((_, _, _, mut gravity, mut groups)) = pickups.get_mut(body) else {
        return;
    };
    gravity.0 = 0.0;
    *groups = CollisionGroups::new(!PLAYER_GROUP, !PLAYER_GROUP);
}

/// Gives a body its gravity and its groups back, and throws it with `throw` when given.
fn release(
    pickups: &mut Query<Carriable<'static>, Without<Player>>,
    body: Entity,
    throw: Option<Vec3>,
) {
    let Some((_, _, mut velocity, mut gravity, mut groups)) = pickups.get_mut(body) else {
        return;
    };
    gravity.0 = 1.0;
    *groups = CollisionGroups::default();
    if let Some(throw) = throw {
        velocity.linear = throw;
    }
}
