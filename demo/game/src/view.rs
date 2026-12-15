//! A view that stays where it is put, for pictures of the game (REQ-DEMO-001).
//!
//! `VIBE_DEMO_VIEW=<x>,<y>,<z>,<tx>,<ty>,<tz>` puts the eye of the player at the first point
//! and turns it towards the second, in each frame, whatever the mouse does. With the
//! engine's `VIBE_RENDER_CAPTURE_PATH` and `VIBE_RENDER_CAPTURE_FRAME`, a picture of a level
//! is the same each time:
//!
//! ```text
//! cd demo/project
//! VIBE_DEMO_VIEW=6.5,2.2,4.5,-2,0.6,-12 VIBE_RENDER_CAPTURE_PATH=courtyard.png \
//!     VIBE_RENDER_CAPTURE_FRAME=120 ../../target/release/vibe-demo
//! ```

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

/// Puts the view of each player at the fixed view, after the player has turned it. The
/// view is a child of the player, which does not turn, so its place is the eye less the
/// place of the player.
pub(crate) fn hold_fixed_view(
    fixed: Option<Res<FixedView>>,
    players: Query<(&Transform, &PlayerState), Without<Camera>>,
    mut views: Query<&mut Transform, With<Camera>>,
) {
    let Some(fixed) = fixed else {
        return;
    };
    for (player, state) in players.iter() {
        let Some(mut view) = state.view.and_then(|view| views.get_mut(view)) else {
            continue;
        };
        let position = fixed.eye - player.position;
        let rotation = fixed.rotation();
        if view.position != position || view.rotation != rotation {
            view.position = position;
            view.rotation = rotation;
        }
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
