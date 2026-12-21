//! The player reads the actions once in a frame, in the phase `Update`: it turns its view at
//! once, and sets what the character and the next fixed steps do.

use vibe_engine::physics::CollisionGroups;
use vibe_engine::prelude::*;

use crate::bindings::{JUMP, LOOK, MOVE, THROW, USE};
use crate::components::{Pickup, Player, PlayerState};

/// The group of collision of the player. A carried thing does not touch it.
pub const PLAYER_GROUP: u32 = 0b1;

/// How far the view turns up or down from the horizon, in radians: 89 degrees.
const MAX_PITCH: f32 = 89.0 * std::f32::consts::PI / 180.0;

/// Gives each new player its [`PlayerState`] and its group of collision. The view is the
/// camera under the player, and the state starts with the direction of that camera.
pub(crate) fn set_up_players(
    mut commands: Commands,
    players: Query<Entity, (With<Player>, Without<PlayerState>)>,
    views: Query<(Entity, &Parent, &Transform), With<Camera>>,
) {
    for player in players.iter() {
        let view = views.iter().find(|(_, parent, _)| parent.0 == player);
        let (yaw, pitch) = view.map_or((0.0, 0.0), |(_, _, view)| yaw_and_pitch(view.rotation));
        let state = PlayerState {
            view: view.map(|(entity, _, _)| entity),
            yaw,
            pitch,
            ..PlayerState::default()
        };
        let groups = CollisionGroups::new(PLAYER_GROUP, u32::MAX);
        commands.insert(player, (state, groups, CharacterMotion::default()));
    }
}

/// Gives each new pickup the velocity and the gravity that carrying it changes.
pub(crate) fn set_up_pickups(
    mut commands: Commands,
    pickups: Query<Entity, (With<Pickup>, Without<Velocity>)>,
) {
    for pickup in pickups.iter() {
        let parts = (
            Velocity::default(),
            GravityScale(1.0),
            CollisionGroups::default(),
        );
        commands.insert(pickup, parts);
    }
}

/// Turns the view by the action `Look`, walks by `Move` in the direction of the view, and
/// notes a jump, a use and a throw for the next fixed step.
pub(crate) fn steer_players(
    mode: Res<crate::mode::Mode>,
    actions: Res<InputActions>,
    keyboard: Res<Keyboard>,
    mouse: Res<Mouse>,
    touches: Res<Touches>,
    mut players: Query<(&Player, &mut PlayerState, &mut CharacterMotion)>,
    mut views: Query<&mut Transform, With<Camera>>,
) {
    if !mode.plays() {
        return;
    }
    let (turn, tilt) = actions.vector(LOOK, &keyboard, &mouse, &touches);
    let (right, ahead) = actions.vector(MOVE, &keyboard, &mouse, &touches);
    let jump = actions.just_pressed(JUMP, &keyboard, &mouse, &touches);
    let use_thing = actions.just_pressed(USE, &keyboard, &mouse, &touches);
    let throw = actions.just_pressed(THROW, &keyboard, &mouse, &touches);
    for (player, mut state, mut motion) in players.iter_mut() {
        state.yaw -= turn;
        state.pitch = (state.pitch + tilt).clamp(-MAX_PITCH, MAX_PITCH);
        let rotation = view_rotation(state.yaw, state.pitch);
        if let Some(mut view) = state.view.and_then(|view| views.get_mut(view)) {
            if view.rotation != rotation {
                view.rotation = rotation;
            }
        }
        let walk = walk_direction(state.yaw, right, ahead) * player.walk_speed;
        if motion.walk != walk {
            motion.walk = walk;
        }
        motion.jump |= jump;
        state.wants_use |= use_thing;
        state.wants_throw |= throw;
    }
}

/// Holds the cursor in the window when the player clicks into it. Escape frees it.
pub(crate) fn grab_cursor(
    mode: Res<crate::mode::Mode>,
    mouse: Res<Mouse>,
    mut cursor: ResMut<CursorGrab>,
) {
    if !mode.plays() {
        return;
    }
    if mouse.just_pressed(MouseButton::Left) && !cursor.is_grabbed() {
        cursor.grab();
    }
}

/// Makes Escape free the cursor.
pub(crate) fn free_cursor_with_escape(mut cursor: ResMut<CursorGrab>) {
    cursor.set_release_key(Some(KeyCode::Escape));
}

/// The rotation of a view turned by `yaw` about the vertical, then tilted by `pitch`.
#[must_use]
pub fn view_rotation(yaw: f32, pitch: f32) -> Quat {
    Quat::from_rotation_y(yaw) * Quat::from_rotation_x(pitch)
}

/// The yaw and the pitch of a view with this rotation: the inverse of [`view_rotation`]
/// for a view that is not rolled.
#[must_use]
pub fn yaw_and_pitch(rotation: Quat) -> (f32, f32) {
    let ahead = rotation * Vec3::NEG_Z;
    let yaw = (-ahead.x).atan2(-ahead.z);
    let pitch = ahead.y.clamp(-1.0, 1.0).asin();
    (yaw, pitch)
}

/// The direction of walking on the ground, for a view turned by `yaw`: `ahead` along the
/// view, `right` to its right. Not longer than one.
fn walk_direction(yaw: f32, right: f32, ahead: f32) -> Vec3 {
    let turn = Quat::from_rotation_y(yaw);
    let direction = turn * Vec3::NEG_Z * ahead + turn * Vec3::X * right;
    direction.clamp_length_max(1.0)
}
