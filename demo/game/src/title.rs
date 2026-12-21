//! The moving view behind the title (REQ-DEMO-004, criterion 1): the camera of the Menu
//! scene travels slowly round the Courtyard, looking into it. Nothing else moves: the scene
//! has no player, and the physics is held still on the title.

use vibe_engine::advanced::serde::{Deserialize, Serialize};
use vibe_engine::math::Vec3;
use vibe_engine::prelude::*;

/// A camera that travels round an ellipse at a steady pace, looking at one point. The Menu
/// scene gives it to its camera.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(crate = "vibe_engine::advanced::serde", default)]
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
    /// The seconds travelled so far. Kept by the demo, not written in a scene.
    #[serde(skip)]
    pub travelled: f32,
}
vibe_engine::component!(TitleTravel);

impl Default for TitleTravel {
    fn default() -> Self {
        Self {
            around: Vec3::new(0.0, 2.0, 0.0),
            radius_x: 4.0,
            radius_z: 4.0,
            look_at: Vec3::ZERO,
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
