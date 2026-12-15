//! The view of a camera that keeps pixel art sharp (REQ-RND-051, ADR-0043).
//!
//! The picture and the [`CameraView`](vibe_renderer::CameraView) of a game both ask
//! [`drawn_view`], so that a click lands on what is drawn.

use glam::{DQuat, DVec3, Mat4};
use vibe_core::ecs::{Entity, World};
use vibe_renderer::{Camera, PixelArtView, Projection, SpritePlace};

use super::{world_transform, CameraData, ExtractedWorldText};

/// How a camera is drawn in a picture of a certain size.
pub(crate) struct DrawnView {
    /// The place in the world.
    pub place: Mat4,
    /// With the height that is drawn.
    pub camera: Camera,
    /// The grid that sprites are drawn on. `None` for a camera that does not ask for one.
    pub art_grid: Option<ArtGrid>,
}

/// The view that a camera draws in a picture of `size` pixels. `None` when the entity is no
/// camera.
pub(crate) fn drawn_view(world: &World, entity: Entity, size: (u32, u32)) -> Option<DrawnView> {
    let camera = world.get::<Camera>(entity)?;
    let place = world_transform(world, entity);
    let fitted = world.get::<PixelArtView>(entity).and_then(|art| {
        let usable = problem(art, &camera.projection).is_none();
        usable.then(|| fit(art, camera, &place, size)).flatten()
    });
    Some(fitted.unwrap_or_else(|| DrawnView {
        place,
        camera: camera.clone(),
        art_grid: None,
    }))
}

/// Why a camera cannot keep pixel art sharp.
fn problem(art: &PixelArtView, projection: &Projection) -> Option<&'static str> {
    if matches!(projection, Projection::Perspective { .. }) {
        return Some("its camera has perspective, with which things far away are smaller");
    }
    let unit = 1.0 / art.pixels_per_unit;
    let usable = unit > 0.0 && unit.is_finite();
    (!usable).then_some("`pixels_per_unit` has to be a finite number above 0")
}

/// The view with whole pixels. `None` for a height that cannot be used: the view is then drawn
/// with the height that the log names.
fn fit(
    art: &PixelArtView,
    camera: &Camera,
    place: &Mat4,
    (width, height): (u32, u32),
) -> Option<DrawnView> {
    let Projection::Orthographic {
        height: asked,
        near,
        far,
    } = camera.projection
    else {
        return None;
    };
    if !camera.projection.has_usable_height() {
        return None;
    }
    let per_unit = f64::from(art.pixels_per_unit);
    let screen_per_unit = per_unit * whole_scale(f64::from(height), f64::from(asked) * per_unit);

    let (_, rotation, position) = place.to_scale_rotation_translation();
    let turn = DQuat::from_array(rotation.to_array().map(f64::from)).normalize();
    let grid = ArtGrid {
        right: turn * DVec3::X,
        up: turn * DVec3::Y,
        per_unit,
    };
    // The middle of a picture with an odd side is the middle of a pixel of the screen. The edge
    // of a pixel of the art has to be beside it.
    let half_pixel = |side: u32| f64::from(side % 2) * 0.5 / screen_per_unit;
    let drawn = grid.nearest(position.as_dvec3()) + grid.right * half_pixel(width)
        - grid.up * half_pixel(height);
    Some(DrawnView {
        place: Mat4::from_rotation_translation(rotation, drawn.as_vec3()),
        camera: Camera {
            projection: Projection::Orthographic {
                height: (f64::from(height) / screen_per_unit) as f32,
                near,
                far,
            },
            ..camera.clone()
        },
        art_grid: Some(grid),
    })
}

/// How many pixels of the screen are one pixel of the art: as many as fit when the view shows
/// `asked` pixels of the art in its height, and at least one.
fn whole_scale(height: f64, asked: f64) -> f64 {
    // A height such as 1.8 units of 100 pixels is not exactly 180 pixels.
    const ROUNDING: f64 = 1e-6;
    (height / asked * (1.0 + ROUNDING)).floor().max(1.0)
}

/// The edges of the pixels of the art, as the camera sees them. They go through the origin of
/// the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ArtGrid {
    right: DVec3,
    up: DVec3,
    /// Pixels of the art in a unit of the world.
    per_unit: f64,
}

/// How far a pixel of a sprite may be from a whole number of pixels of the grid.
const NEARLY: f64 = 1e-4;

impl ArtGrid {
    /// The nearest point in which edges of the grid cross, at the same depth. It is the same to
    /// the last bit for all points that have the same one.
    fn nearest(&self, point: DVec3) -> DVec3 {
        let ahead = self.right.cross(self.up);
        let on_grid = |axis: DVec3| axis * (self.whole(point.dot(axis)) / self.per_unit);
        on_grid(self.right) + on_grid(self.up) + ahead * point.dot(ahead)
    }

    /// The whole pixel nearest to a length in the world. Halves go up, also when they are a
    /// little less than a half because of rounding: the middle of a sprite of 15 pixels is at a
    /// half, and two things that move together have to change at the same time.
    fn whole(&self, length: f64) -> f64 {
        const BELOW_A_HALF: f64 = 1.0 / 128.0;
        (length * self.per_unit + 0.5 + BELOW_A_HALF).floor()
    }

    /// A move by `along` units of the world to the right and up, rounded to whole pixels of the
    /// art as [`Self::nearest`] rounds: a layer that is moved by the place of the camera stays
    /// on the same pixels of the screen as the camera.
    pub fn whole_move(&self, [right, up]: [f64; 2]) -> DVec3 {
        let whole = |length: f64| self.whole(length) / self.per_unit;
        self.right * whole(right) + self.up * whole(up)
    }

    /// The right and the up of the grid in the world.
    pub fn axes(&self) -> [DVec3; 2] {
        [self.right, self.up]
    }

    /// Where a sprite is drawn whose picture, or the part of it, has `size` pixels.
    ///
    /// The place of its entity goes to the nearest crossing, as the place of the camera does. So
    /// a sprite that moves with the camera stays where it is on the screen. When the edges of
    /// the pixels of the sprite are then between those of the grid, as with an anchor in the
    /// middle of 15 pixels, the sprite is moved on to the grid. That is always the same way, so
    /// it does not move on the screen either.
    pub fn place(&self, sprite: &SpritePlace, anchor: [f32; 2], size: [u32; 2]) -> SpritePlace {
        let [right, down, place] = [sprite.right, sprite.down, sprite.anchor]
            .map(|vector| DVec3::from_array(vector.map(f64::from)));
        let mut drawn = self.nearest(place);
        if self.covers_whole_pixels(right, down) {
            let part = |side: usize| f64::from(anchor[side]) * f64::from(size[side]);
            let corner = -(right * part(0) + down * part(1));
            drawn += self.nearest(corner) - corner;
        }
        SpritePlace {
            anchor: drawn.as_vec3().to_array(),
            ..*sprite
        }
    }

    /// Whether each pixel of a sprite with these sides covers whole pixels of the grid: it
    /// faces the camera, is not turned or turned by quarters, and is not made larger by a part.
    fn covers_whole_pixels(&self, right: DVec3, down: DVec3) -> bool {
        let is_whole = |side: DVec3| {
            let [x, y] = [self.right, self.up].map(|axis| side.dot(axis) * self.per_unit);
            let whole =
                self.right * (x.round() / self.per_unit) + self.up * (y.round() / self.per_unit);
            let is_along_one = (x.round() == 0.0) != (y.round() == 0.0);
            is_along_one && side.distance(whole) * self.per_unit < NEARLY
        };
        is_whole(right) && is_whole(down)
    }
}

/// Puts the texts in the world at whole pixels of the art, if the camera asks for that. The
/// name above a sprite then stays above it.
pub(super) fn place_texts(camera: &CameraData, texts: &mut [ExtractedWorldText]) {
    let Some(grid) = &camera.art_grid else {
        return;
    };
    for text in texts {
        let place = text.transform.w_axis.truncate().as_dvec3();
        text.transform.w_axis = grid.nearest(place).as_vec3().extend(1.0);
    }
}

/// Why the camera of the frame before could not keep pixel art sharp, so that a warning is
/// written once and not in every frame.
#[derive(Default)]
struct KnownProblem(Option<&'static str>);
vibe_core::resource!(KnownProblem);

/// Writes a warning when the frame is drawn from a camera that cannot keep pixel art sharp as it
/// is asked to, and again only for another reason or after a camera that can. Returns whether it
/// wrote one.
pub(super) fn warn_if_unusable(world: &mut World, entity: Entity) -> bool {
    let reason = || {
        let art = world.get::<PixelArtView>(entity)?;
        problem(art, &world.get::<Camera>(entity)?.projection)
    };
    let reason = reason();
    let before = world
        .get_resource::<KnownProblem>()
        .and_then(|known| known.0);
    if reason == before {
        return false;
    }
    world.insert_resource(KnownProblem(reason));
    if let Some(reason) = reason {
        log::warn!("The `PixelArtView` of entity {entity:?} changes nothing: {reason}");
    }
    reason.is_some()
}

#[cfg(test)]
mod tests;
