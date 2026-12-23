//! The title (REQ-DEMO-004, criterion 1): the start scene of the project, the Courtyard,
//! without its player and exits, seen from a camera that travels slowly round it.
//!
//! The title is made from the scene as it is loaded, in a build from its pack as well:
//! `leave_out_gameplay` turns off the player, with its camera, and the exits, and
//! `keep_title_view` adds the travelling camera while the title is shown. Nothing else
//! moves: the physics is held still on the title.

use vibe_engine::ecs::{Commands, Entity, With, Without};
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;
use vibe_engine::renderer::CameraExposure;

use crate::change::SceneChanges;
use crate::components::{LevelExit, Player};
use crate::mode::Mode;

/// A camera that travels round an ellipse at a steady pace, looking at one point: the
/// view behind the title.
#[derive(Debug, Clone, PartialEq)]
pub struct TitleTravel {
    /// The centre of the ellipse, at the height of the camera.
    pub around: Vec3,
    /// The half width of the ellipse along x, in metres.
    pub radius_x: f32,
    /// The half depth of the ellipse along z, in metres.
    pub radius_z: f32,
    /// The point that the camera looks at.
    pub look_at: Vec3,
    /// The seconds of one round. Default 90.
    pub seconds: f32,
    /// The seconds travelled so far.
    pub travelled: f32,
}
vibe_engine::component!(TitleTravel);

/// The name of the camera of the title.
pub const TITLE_VIEW: &str = "TitleView";

/// The exposure of the title view, as the camera of the player has it.
pub const TITLE_EV100: f32 = 13.0;

/// An entity of a scene that the title leaves out: a player or an exit, turned off. The
/// scene keeps it; a level entered from the title is loaded again from its file.
#[derive(Debug, Clone, Copy)]
pub struct LeftOut;
vibe_engine::component!(LeftOut);

impl Default for TitleTravel {
    /// The travel round the Courtyard: in front of its gate, looking at the well.
    fn default() -> Self {
        Self {
            around: Vec3::new(0.0, 2.2, -4.5),
            radius_x: 4.5,
            radius_z: 6.5,
            look_at: Vec3::new(0.0, 1.2, -6.0),
            seconds: 90.0,
            travelled: 0.0,
        }
    }
}

impl TitleTravel {
    /// Where the camera is after `seconds` of travel.
    #[must_use]
    pub fn position(&self, seconds: f32) -> Vec3 {
        let angle = std::f32::consts::TAU * seconds / self.seconds.max(1.0);
        let offset = Vec3::new(
            self.radius_x * angle.sin(),
            0.0,
            self.radius_z * angle.cos(),
        );
        self.around + offset
    }

    /// The pose of the camera after `seconds` of travel: at [`Self::position`], looking at
    /// [`Self::look_at`] with the world's up.
    #[must_use]
    pub fn pose(&self, seconds: f32) -> (Vec3, Quat) {
        let at = self.position(seconds);
        let ahead = (self.look_at - at).normalize_or(Vec3::NEG_Z);
        let yaw = (-ahead.x).atan2(-ahead.z);
        let pitch = ahead.y.clamp(-1.0, 1.0).asin();
        (at, crate::player::view_rotation(yaw, pitch))
    }
}

/// Moves each title view on by the time of the frame.
pub(crate) fn travel_title_views(
    time: Res<Time>,
    mut views: Query<(&mut TitleTravel, &mut Transform)>,
) {
    let step = time.delta_secs();
    for (mut travel, mut transform) in views.iter_mut() {
        travel.travelled = (travel.travelled + step) % travel.seconds.max(1.0);
        let (position, rotation) = travel.pose(travel.travelled);
        transform.position = position;
        transform.rotation = rotation;
    }
}

/// Turns off the players and exits of the title: of the scene of a pending change to the
/// title while it is staged, so that they are never on, and of the scene shown on the
/// title, for the start scene.
pub(crate) fn leave_out_gameplay(
    mode: Res<Mode>,
    changes: Res<SceneChanges>,
    players: Query<(Entity, Option<&Staged>), (With<Player>, Without<LeftOut>)>,
    exits: Query<(Entity, Option<&Staged>), (With<LevelExit>, Without<LeftOut>)>,
    mut commands: Commands,
) {
    let to_title = changes.pending().filter(|destination| destination.title);
    let title_change = to_title.and(changes.pending_request());
    for (entity, staged) in players.iter().chain(exits.iter()) {
        let of_title = match staged {
            Some(Staged(request)) => Some(request) == title_change.as_ref(),
            None => *mode == Mode::Title,
        };
        if of_title {
            commands.insert(entity, LeftOut);
            commands.set_active(entity, false);
        }
    }
}

/// Whether the title view is to be there: with the title and without a level, from the moment
/// at which the scene took over, before its first picture, so that the scene is prepared for
/// the view that the player will see. `None` leaves it as it is, while a change loads or fails.
fn wants_view(mode: Mode, taken_over: Option<bool>) -> Option<bool> {
    match mode {
        Mode::Title => Some(true),
        Mode::Playing | Mode::Paused => Some(false),
        Mode::Loading => taken_over,
        _ => None,
    }
}

/// Keeps one travelling camera while the title is shown, and none while a level plays.
pub(crate) fn keep_title_view(
    mode: Res<Mode>,
    (changes, scenes): (Res<SceneChanges>, Res<Scenes>),
    views: Query<Entity, With<TitleTravel>>,
    mut commands: Commands,
) {
    let request = changes.pending_request();
    let taken_over = request.is_some_and(|request| scenes.has_taken_over(request));
    let to_title = changes.pending().filter(|_| taken_over);
    match wants_view(*mode, to_title.map(|to| to.title)) {
        Some(true) if views.is_empty() => {
            let travel = TitleTravel::default();
            let (position, rotation) = travel.pose(0.0);
            commands.spawn((
                Name::new(TITLE_VIEW),
                Transform::from_position(position).with_rotation(rotation),
                Camera::perspective(70.0, 0.1, 500.0),
                CameraExposure::new(TITLE_EV100),
                travel,
            ));
        }
        Some(false) => {
            for view in &views {
                commands.despawn(view);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_demo_005_the_view_of_a_scene_is_there_as_soon_as_the_scene_took_over() {
        assert_eq!(
            wants_view(Mode::Loading, None),
            None,
            "the scene before is there"
        );
        assert_eq!(wants_view(Mode::Loading, Some(true)), Some(true));
        assert_eq!(wants_view(Mode::Loading, Some(false)), Some(false));
        assert_eq!(wants_view(Mode::Title, None), Some(true));
        assert_eq!(wants_view(Mode::Playing, None), Some(false));
        assert_eq!(wants_view(Mode::Failed, None), None);
    }
}
