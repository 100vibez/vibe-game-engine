//! The camera follows the character, and stops at the edges of the field. On the title screen
//! it drifts slowly around the meadow.

use std::f32::consts::TAU;

use vibe_engine::prelude::*;

use crate::mode::Mode;
use crate::{field, hero::Hero};

/// How long the camera of the title screen takes to go once around the meadow, in seconds:
/// about two thirds of a square in a second.
pub const DRIFT_SECONDS: f32 = 90.0;

/// How far from the middle of the field the drift goes, in units of the world, to the sides
/// and up and down. The edges of the field stop it as they stop the camera that follows.
const DRIFT_REACH: Vec2 = Vec2::new(9.0, 5.5);

/// The seconds that the camera of the title screen has drifted.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drift(pub f32);
resource!(Drift);

/// Puts the camera over the character. It is at exactly the same place, so that the character
/// stays on the same pixels of the screen while it walks.
///
/// How much the camera shows comes from the last picture, so that the game does not have to
/// know how it is drawn. Before the first picture there is none.
pub(crate) fn follow_hero(
    (mode, view): (Res<Mode>, OptionalRes<CameraView>),
    heroes: Query<&Transform, (With<Hero>, Without<Camera>)>,
    mut cameras: Query<&mut Transform, With<Camera>>,
) {
    if *mode == Mode::Title {
        return;
    }
    let Some(hero) = heroes.single() else {
        return;
    };
    let shown = view.get().map_or(Vec2::ZERO, shown_size);
    let place = camera_place(hero.position.truncate(), shown);
    for mut camera in &mut cameras {
        camera.position = place.extend(camera.position.z);
    }
}

/// Drifts around the meadow on the title screen, on an ellipse, from below its middle. It
/// starts there each time the title screen comes.
pub(crate) fn drift_over_the_meadow(
    (time, mode): (Res<Time>, Res<Mode>),
    mut drift: ResMut<Drift>,
    view: OptionalRes<CameraView>,
    mut cameras: Query<&mut Transform, With<Camera>>,
) {
    if *mode != Mode::Title {
        if drift.0 != 0.0 {
            drift.0 = 0.0;
        }
        return;
    }
    let shown = view.get().map_or(Vec2::ZERO, shown_size);
    let place = camera_place(drift_place(drift.0), shown);
    drift.0 += time.delta_secs();
    for mut camera in &mut cameras {
        camera.position = place.extend(camera.position.z);
    }
}

/// Where the camera of the title screen is after drifting for `seconds`, before the edges of
/// the field stop it.
fn drift_place(seconds: f32) -> Vec2 {
    let angle = TAU * seconds / DRIFT_SECONDS;
    let middle = field::SIZE / 2.0;
    middle + DRIFT_REACH * Vec2::new(angle.sin(), -angle.cos())
}

/// The width and the height of what a camera without perspective shows, in units of the world.
fn shown_size(view: &CameraView) -> Vec2 {
    let corner = view.ray(view.corner()).origin;
    let other_corner = view.ray(view.corner() + view.size()).origin;
    (other_corner - corner).truncate().abs()
}

/// The middle of the view: as near to the character as the edges of the field allow. A view
/// that is larger than the field shows it in its middle.
fn camera_place(hero: Vec2, shown: Vec2) -> Vec2 {
    let half = (shown / 2.0).min(field::SIZE / 2.0);
    hero.clamp(half, field::SIZE - half)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_is_over_the_character_until_an_edge() {
        let shown = Vec2::new(20.0, 11.25);
        let middle = field::SIZE / 2.0;
        assert_eq!(camera_place(middle, shown), middle);
        assert_eq!(camera_place(Vec2::ZERO, shown), shown / 2.0);
        let far = camera_place(field::SIZE, shown);
        assert_eq!(far, field::SIZE - shown / 2.0);
    }

    #[test]
    fn the_title_camera_goes_around_the_meadow_inside_the_field() {
        let shown = Vec2::new(20.0, 11.25);
        let middle = field::SIZE / 2.0;
        assert_eq!(drift_place(0.0), middle - Vec2::new(0.0, DRIFT_REACH.y));
        let half = drift_place(DRIFT_SECONDS / 2.0);
        assert!((half - middle - Vec2::new(0.0, DRIFT_REACH.y)).length() < 1e-4);
        for step in 0..100 {
            let place = drift_place(DRIFT_SECONDS * step as f32 / 100.0);
            assert_eq!(camera_place(place, shown), place, "{step}");
        }
    }

    #[test]
    fn a_view_larger_than_the_field_shows_its_middle() {
        let place = camera_place(Vec2::new(2.0, 3.0), Vec2::new(60.0, 10.0));
        assert_eq!(place, Vec2::new(field::SIZE.x / 2.0, 5.0));
    }
}
