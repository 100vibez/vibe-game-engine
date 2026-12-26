//! The rectangle in which the engine draws a sprite, for the hit test, Focus and the mark of
//! the selection (REQ-EDITOR-148, ADR-0080).
//!
//! A sprite is hit anywhere in its rectangle, also where its picture is transparent. The
//! rectangle is the one of the sprite pass: the part of the picture (`rect`, or the whole
//! picture), its pixels per unit and its anchor, turned, scaled and mirrored as the engine's
//! row of the sprite ([`SpriteRow`]) places it. A sprite that faces the camera is turned to
//! the camera of the viewport, as the engine draws it there.

use std::path::PathBuf;
use std::time::SystemTime;

use glam::{Mat4, Vec2, Vec3};
use vibe_assets::AssetRoot;
use vibe_renderer::{Ray, Sprite, SpriteRow};

use super::{triangle_hit, Shapes};

/// The corners of the quad of a sprite in the world: its top left, top right, bottom right
/// and bottom left as the picture has them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SpriteRect {
    pub corners: [Vec3; 4],
}

impl SpriteRect {
    /// The rectangle of `sprite` on an entity at `place`, its world matrix, seen by a camera
    /// with the view matrix `view`. `picture` is the size of the picture in pixels, which
    /// counts when the sprite shows all of it; without one the engine draws one pixel. `None`
    /// when the engine does not draw the sprite.
    pub(crate) fn new(
        sprite: &Sprite,
        (place, view): (&Mat4, &Mat4),
        picture: Option<[u32; 2]>,
    ) -> Option<Self> {
        let row = SpriteRow::new(sprite, place).ok()?;
        let size = match sprite.rect {
            Some(rect) => Vec2::new(rect.width as f32, rect.height as f32),
            None => Vec2::from(picture.unwrap_or([1, 1]).map(|side| side as f32)),
        };
        let seen = row.place_seen_from(view);
        let [right, down, anchor] = [seen.right, seen.down, seen.anchor];
        let corner = |x: f32, y: f32| {
            let local = (Vec2::new(x, y) - Vec2::from(row.anchor)) * size;
            Vec3::from(anchor) + Vec3::from(right) * local.x + Vec3::from(down) * local.y
        };
        let corners = [
            corner(0.0, 0.0),
            corner(1.0, 0.0),
            corner(1.0, 1.0),
            corner(0.0, 1.0),
        ];
        Some(Self { corners })
    }

    /// Whether `ray` meets the rectangle, from either side.
    pub(crate) fn is_hit(&self, ray: &Ray) -> bool {
        let [a, b, c, d] = self.corners;
        [[a, b, c], [a, c, d]]
            .iter()
            .any(|triangle| triangle_hit(ray, triangle, None).is_some())
    }

    /// The ball around the rectangle, as its centre and its radius.
    pub(crate) fn sphere(&self) -> (Vec3, f32) {
        let centre = self.corners.iter().sum::<Vec3>() / 4.0;
        let radius = self.corners.iter().map(|corner| corner.distance(centre));
        (centre, radius.fold(0.0, f32::max))
    }
}

/// The size of a picture, and when its file was changed.
pub(super) type KnownSize = (Option<SystemTime>, Option<[u32; 2]>);

impl Shapes {
    /// The size in pixels of the picture that a sprite names, read from the head of its file
    /// under `root`; `None` when it cannot be read. It is read again when the file changes.
    pub(crate) fn picture_size(&mut self, name: &str, root: &AssetRoot) -> Option<[u32; 2]> {
        let file = PathBuf::from(root.file_of(name));
        let changed = std::fs::metadata(&file)
            .and_then(|file| file.modified())
            .ok();
        if let Some((when, size)) = self.pictures.get(&file) {
            if *when == changed {
                return *size;
            }
        }
        let size = image::image_dimensions(&file)
            .inspect_err(|error| log::debug!("No size of {}: {error}", file.display()))
            .ok()
            .map(|(width, height)| [width, height]);
        self.pictures.insert(file, (changed, size));
        size
    }
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::view::look_at_mat4;
    use glam::Quat;
    use vibe_renderer::{PictureRect, SpriteFacing};

    use super::*;

    fn close(a: Vec3, b: Vec3) -> bool {
        a.abs_diff_eq(b, 1e-5)
    }

    /// A ray down the Z axis through (x, y).
    fn down_z(x: f32, y: f32) -> Ray {
        Ray::new(Vec3::new(x, y, 10.0), Vec3::NEG_Z)
    }

    #[test]
    fn req_editor_148_the_rectangle_has_the_size_of_the_part_and_its_anchor() {
        // 40 by 20 pixels at 10 a unit, standing on the middle of its lower edge.
        let sprite = Sprite::new("hero.png")
            .with_rect(PictureRect::new(8, 8, 40, 20))
            .with_pixels_per_unit(10.0)
            .with_anchor([0.5, 1.0]);
        let place = Mat4::from_translation(Vec3::new(5.0, 1.0, 2.0));
        let rect =
            SpriteRect::new(&sprite, (&place, &Mat4::IDENTITY), Some([512, 512])).expect("drawn");
        assert!(close(rect.corners[0], Vec3::new(3.0, 3.0, 2.0)));
        assert!(close(rect.corners[2], Vec3::new(7.0, 1.0, 2.0)));
        assert!(rect.is_hit(&down_z(6.9, 2.9)));
        assert!(!rect.is_hit(&down_z(7.1, 2.0)));
        assert!(!rect.is_hit(&down_z(5.0, 0.9)), "below the anchor");
    }

    #[test]
    fn req_editor_148_the_rectangle_follows_rotation_scale_and_mirror() {
        let sprite = Sprite {
            mirror_x: true,
            ..Sprite::default().with_pixels_per_unit(100.0)
        };
        // The whole picture, 200 by 100 pixels: 2 by 1 units around its middle.
        let turn = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let place =
            Mat4::from_scale_rotation_translation(Vec3::new(2.0, 1.0, 1.0), turn, Vec3::ZERO);
        let rect =
            SpriteRect::new(&sprite, (&place, &Mat4::IDENTITY), Some([200, 100])).expect("drawn");
        // Turned a quarter, the width of 4 units lies along Y, the height of 1 along X.
        assert!(rect.is_hit(&down_z(0.4, 1.9)));
        assert!(!rect.is_hit(&down_z(0.6, 0.0)));
        assert!(!rect.is_hit(&down_z(0.0, 2.1)));
        // Mirrored, the left of the picture is on the other side.
        assert!(
            close(rect.corners[0], Vec3::new(-0.5, 2.0, 0.0)),
            "{:?}",
            rect.corners
        );
        let (centre, radius) = rect.sphere();
        assert!(close(centre, Vec3::ZERO) && (radius - 4.25_f32.sqrt()).abs() < 1e-4);
    }

    #[test]
    fn req_rnd_068_a_sprite_that_faces_the_camera_is_hit_where_it_is_drawn() {
        let sprite = Sprite::default()
            .with_pixels_per_unit(1.0)
            .with_facing(SpriteFacing::Camera);
        // A camera on +X that looks at the origin. Its right is -Z, so the sprite of 4 by 2
        // pixels is turned across the X axis.
        let view = look_at_mat4(Vec3::new(10.0, 0.0, 0.0), Vec3::ZERO, Vec3::Y);
        let rect = SpriteRect::new(&sprite, (&Mat4::IDENTITY, &view), Some([4, 2])).expect("drawn");
        let along_x = |y, z| Ray::new(Vec3::new(10.0, y, z), Vec3::NEG_X);
        assert!(rect.is_hit(&along_x(0.9, 1.9)));
        assert!(!rect.is_hit(&along_x(0.0, 2.1)));
        assert!(
            close(rect.corners[0], Vec3::new(0.0, 1.0, 2.0)),
            "{:?}",
            rect.corners
        );
        // Where it would be if it faced its entity, nothing is hit.
        assert!(!rect.is_hit(&down_z(1.5, 0.0)));
    }

    #[test]
    fn req_editor_148_a_sprite_that_is_not_drawn_has_no_rectangle() {
        let flat = Sprite::default().with_pixels_per_unit(0.0);
        assert_eq!(
            SpriteRect::new(&flat, (&Mat4::IDENTITY, &Mat4::IDENTITY), Some([4, 4])),
            None
        );
        let empty = Sprite::default().with_rect(PictureRect::new(0, 0, 0, 4));
        assert_eq!(
            SpriteRect::new(&empty, (&Mat4::IDENTITY, &Mat4::IDENTITY), Some([4, 4])),
            None
        );
        // Without its picture, the engine draws one pixel.
        let lone = Sprite::default().with_pixels_per_unit(1.0);
        let rect = SpriteRect::new(&lone, (&Mat4::IDENTITY, &Mat4::IDENTITY), None).expect("drawn");
        assert!(close(rect.corners[0], Vec3::new(-0.5, 0.5, 0.0)));
    }

    #[test]
    fn req_editor_148_the_size_of_a_picture_is_read_from_its_file() {
        let dir = tempfile::TempDir::new().expect("temp dir");
        image::RgbaImage::new(30, 12)
            .save(dir.path().join("hero.png"))
            .expect("a picture");
        let mut shapes = Shapes::default();
        let root = AssetRoot::new(dir.path());
        assert_eq!(shapes.picture_size("hero.png", &root), Some([30, 12]));
        assert_eq!(shapes.picture_size("gone.png", &root), None);
    }
}
