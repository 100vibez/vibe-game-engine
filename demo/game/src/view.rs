//! A view that stays where it is put, for pictures of the game (REQ-DEMO-001).
//!
//! `VIBE_DEMO_VIEW=<x>,<y>,<z>,<tx>,<ty>,<tz>` puts the eye of the player at the first point
//! and turns it towards the second, in each frame, whatever the mouse and the keys do. The
//! view then stays in the world, not under the player, and the player stands still. With the
//! engine's `VIBE_RENDER_CAPTURE_PATH` and `VIBE_RENDER_CAPTURE_FRAME`, a picture of a level
//! is the same each time:
//!
//! ```text
//! cd demo/project
//! VIBE_DEMO_VIEW=6.5,2.2,4.5,-2,0.6,-12 VIBE_RENDER_CAPTURE_PATH=courtyard.png \
//!     VIBE_RENDER_CAPTURE_FRAME=120 ../../target/release/vibe-demo
//! ```

use vibe_engine::ecs::Mut;
use vibe_engine::prelude::*;

use crate::components::PlayerState;

/// The environment variable that names the fixed view: six numbers, separated by commas,
/// for the eye and the point that it looks at, in metres.
pub const FIXED_VIEW: &str = "VIBE_DEMO_VIEW";

/// The eye of the player and the point that it looks at, held in each frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FixedView {
    /// Where the eye is, in the world.
    pub eye: Vec3,
    /// The point that the eye looks at.
    pub target: Vec3,
}
vibe_engine::resource!(FixedView);

/// Both rows of shelves, looking towards the Tower exit.
pub const ARCHIVE_ROOMS: FixedView = FixedView {
    eye: Vec3::new(0.0, 1.65, -20.3),
    target: Vec3::new(0.0, 1.7, -32.0),
};

/// Both plates and the switch beyond their open gate.
pub const ARCHIVE_LEVER: FixedView = FixedView {
    eye: Vec3::new(0.0, 2.4, -7.2),
    target: Vec3::new(0.0, 1.1, -13.0),
};

impl FixedView {
    /// The view of six numbers separated by commas: the eye, then the target. `None` when
    /// the text is not six numbers, or when the eye is on the target.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let numbers: Vec<f32> = text
            .split(',')
            .map(|part| part.trim().parse::<f32>().ok())
            .collect::<Option<_>>()?;
        let [x, y, z, tx, ty, tz] = numbers.as_slice() else {
            return None;
        };
        let (eye, target) = (Vec3::new(*x, *y, *z), Vec3::new(*tx, *ty, *tz));
        let finite = eye.is_finite() && target.is_finite();
        (finite && eye.distance(target) > f32::EPSILON).then_some(Self { eye, target })
    }

    /// The view that [`FIXED_VIEW`] names, if it names one. A value that is not a view is
    /// said in the log and left out.
    #[must_use]
    pub fn from_environment() -> Option<Self> {
        let text = std::env::var(FIXED_VIEW).ok()?;
        let view = Self::parse(&text);
        if view.is_none() {
            log::warn!("{FIXED_VIEW}={text} is not six numbers for an eye and a target");
        }
        view
    }

    /// The turn of a view that looks from the eye at the target, along its local -Z, not
    /// rolled.
    #[must_use]
    pub fn rotation(&self) -> Quat {
        let ahead = (self.target - self.eye).normalize();
        let yaw = (-ahead.x).atan2(-ahead.z);
        crate::player::view_rotation(yaw, ahead.y.clamp(-1.0, 1.0).asin())
    }
}

/// Holds the view of each player at the fixed view, after the player has turned it, and
/// keeps the player still.
///
/// The view leaves the player and stays in the world where the fixed view puts it. Under
/// the player it would be drawn where the player is drawn, between its last two fixed steps
/// (REQ-PHYS-003): a little apart from the eye whenever the player moves, by an amount that
/// depends on the length of the frames. The player does not walk, jump, pick up or throw,
/// so that keys that reach the window do not change the level that the picture shows.
pub(crate) fn hold_fixed_view(
    fixed: Option<Res<FixedView>>,
    mut commands: Commands,
    mut players: Query<(&mut PlayerState, &mut CharacterMotion)>,
    mut views: Query<(Entity, &mut Transform, Option<&Parent>), With<Camera>>,
) {
    let Some(fixed) = fixed else {
        return;
    };
    let rotation = fixed.rotation();
    for (mut state, mut motion) in players.iter_mut() {
        hold_still(&mut state, &mut motion);
        let Some((view, mut transform, parent)) = state.view.and_then(|view| views.get_mut(view))
        else {
            continue;
        };
        if parent.is_some() {
            commands.remove_parent(view);
        }
        if transform.position != fixed.eye || transform.rotation != rotation {
            transform.position = fixed.eye;
            transform.rotation = rotation;
        }
    }
}

/// Takes back what the player asked for in this frame: a walk, a jump, a use and a throw.
fn hold_still(state: &mut Mut<PlayerState>, motion: &mut Mut<CharacterMotion>) {
    if motion.walk != Vec3::ZERO || motion.jump {
        motion.walk = Vec3::ZERO;
        motion.jump = false;
    }
    if state.wants_use || state.wants_throw {
        state.wants_use = false;
        state.wants_throw = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_demo_001_a_view_is_six_numbers() {
        let view = FixedView::parse("6.5, 2.2, 4.5, -2, 0.6, -12").expect("a view");
        assert_eq!(view.eye, Vec3::new(6.5, 2.2, 4.5));
        assert_eq!(view.target, Vec3::new(-2.0, 0.6, -12.0));
        for wrong in [
            "",
            "1,2,3",
            "1,2,3,4,5,6,7",
            "1,2,x,4,5,6",
            "1,2,3,1,2,3",
            "nan,0,0,1,1,1",
        ] {
            assert_eq!(FixedView::parse(wrong), None, "{wrong:?}");
        }
    }

    #[test]
    fn req_demo_001_the_view_looks_at_the_target() {
        let view = FixedView::parse("1,2,3,4,0,-5").expect("a view");
        let ahead = view.rotation() * Vec3::NEG_Z;
        let towards = (view.target - view.eye).normalize();
        assert!(ahead.distance(towards) < 1e-5, "{ahead} {towards}");
        let right = view.rotation() * Vec3::X;
        assert!(right.y.abs() < 1e-5, "not rolled: {right}");
    }
}
