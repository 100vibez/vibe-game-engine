//! The camera follows the character, and stops at the edges of the field.

use vibe_engine::prelude::*;

use crate::{field, hero::Hero};

/// Puts the camera over the character. It is at exactly the same place, so that the character
/// stays on the same pixels of the screen while it walks.
///
/// How much the camera shows comes from the last picture, so that the game does not have to
/// know how it is drawn. Before the first picture there is none.
pub(crate) fn follow_hero(
    view: OptionalRes<CameraView>,
    heroes: Query<&Transform, (With<Hero>, Without<Camera>)>,
    mut cameras: Query<&mut Transform, With<Camera>>,
) {
    let Some(hero) = heroes.single() else {
        return;
    };
    let shown = view.get().map_or(Vec2::ZERO, shown_size);
    let place = camera_place(hero.position.truncate(), shown);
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
    fn a_view_larger_than_the_field_shows_its_middle() {
        let place = camera_place(Vec2::new(2.0, 3.0), Vec2::new(60.0, 10.0));
        assert_eq!(place, Vec2::new(field::SIZE.x / 2.0, 5.0));
    }
}
