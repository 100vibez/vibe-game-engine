//! The camera: it follows the character, and stops at the edges of the level.

use vibe_engine::core::StepPoses;
use vibe_engine::prelude::*;

use crate::player::Player;
use crate::{level, PIXELS_PER_UNIT, VIEW};

/// Puts the camera at the lower left corner of the level. It sees as many units of the world
/// as the view has pixels, so that a pixel of the pictures is a pixel of the view.
pub(crate) fn spawn_camera(mut commands: Commands) {
    let height = VIEW.1 as f32 / PIXELS_PER_UNIT;
    let place = Vec3::new(0.0, 0.0, 10.0);
    commands.spawn((
        Name::new("Camera"),
        Transform::from_position(place),
        Camera::orthographic(height, 0.1, 100.0),
        PixelArtView::new(PIXELS_PER_UNIT),
    ));
}

/// Puts the camera over the character, where it is drawn.
///
/// The physics moves the body in fixed steps, and the picture shows it between the last two
/// of them ([`StepPoses`]). The camera goes to the same place, so that the character stays on
/// the same pixels of the screen while it runs.
///
/// How much the camera shows comes from the last picture, so that the game does not have to
/// know how it is drawn. Before the first picture there is none.
pub(crate) fn follow_player(
    poses: Res<StepPoses>,
    fixed: Res<FixedTime>,
    view: OptionalRes<CameraView>,
    players: Query<(Entity, &Transform), (With<Player>, Without<Camera>)>,
    mut cameras: Query<&mut Transform, With<Camera>>,
) {
    let Some((player, transform)) = players.single() else {
        return;
    };
    let drawn = poses.drawn(player, transform, fixed.interpolation());
    let middle = drawn.map_or(transform.position, |pose| pose.position);
    let shown = view.get().map_or(Vec2::ZERO, shown_size);
    let place = camera_place(middle.truncate(), shown);
    for mut camera in &mut cameras {
        camera.position = place.extend(camera.position.z);
    }
}

/// The width and the height of what a camera without perspective shows, in units of the world.
fn shown_size(view: &CameraView) -> Vec2 {
    let corner = view.ray(view.corner()).origin;
    let other_corner = view.ray(view.corner() + view.size()).origin;
    (other_corner - corner).truncate().abs()
}

/// The middle of the view: as near to the character as the edges of the level allow. A view
/// that is larger than the level shows it in its middle.
fn camera_place(player: Vec2, shown: Vec2) -> Vec2 {
    let half = (shown / 2.0).min(level::SIZE / 2.0);
    player.clamp(half, level::SIZE - half)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_is_over_the_character_until_an_edge() {
        let shown = Vec2::new(30.0, 16.875);
        let middle = level::SIZE / 2.0;
        assert_eq!(camera_place(middle, shown), middle);
        assert_eq!(camera_place(Vec2::new(3.5, 3.4), shown), shown / 2.0);
        let far = camera_place(level::SIZE, shown);
        assert_eq!(far, level::SIZE - shown / 2.0);
    }

    #[test]
    fn a_view_larger_than_the_level_shows_its_middle() {
        let place = camera_place(Vec2::new(2.0, 3.0), Vec2::new(120.0, 10.0));
        assert_eq!(place, Vec2::new(level::SIZE.x / 2.0, 5.0));
    }
}
