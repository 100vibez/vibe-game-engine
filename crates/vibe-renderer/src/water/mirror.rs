//! The part of the mirrored view that the water can show (issue #1728).
//!
//! A pond far off fills a small part of the picture. Only what stands over that part is drawn into
//! its mirror. The picture of the mirror keeps its size and its projection, so no pixel changes.

use glam::{Mat4, Vec2, Vec3, Vec4};

use crate::culling::Frustum;
use crate::objects::Bounds;
use crate::slots::WaterReflection;

/// Guard band for lookups displaced by the ripple normal.
pub(super) const GUARD: f32 = 1.06;

/// The steepest slope of the ripples of strength 1: each wave of `ripple_normal` in
/// `level_water.wgsl` at its steepest, all in one direction.
pub(super) const STEEPEST: f32 = 0.008 * 0.858 + 0.003 * 1.410 + 0.001 * 2.885;

/// How far the blur of `mirrored_view` reaches at roughness 1, in heights of the picture.
const BLUR: f32 = 0.008 * 14.0;

/// The angle between the middle of the picture and a mirrored ray from which on the whole mirrored
/// view is drawn, in radians. At a right angle there is no bound for the place that a ray meets.
const WIDEST: f32 = 1.5;

/// How much of what the camera shows is in the mirrored view. The picture of it has half the
/// height of the frame, and the ripples break it up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MirroredDetail {
    /// How many levels of detail coarser things are than the camera shows them.
    pub steps: usize,
    /// How many pixels of the mirrored picture a thing fills from side to side at least. What
    /// sends out light is there at any size.
    pub least: f32,
}

impl MirroredDetail {
    pub fn of(reflection: WaterReflection) -> Option<Self> {
        let (steps, least) = match reflection {
            WaterReflection::MirroredView => (1, 2.),
            WaterReflection::CoarseMirroredView => (2, 4.),
            WaterReflection::SkyAndProbes => return None,
        };
        Some(Self { steps, least })
    }
}

/// How large things are on the mirrored picture.
pub(super) struct Sizes {
    /// From the world to the mirrored eye.
    view: Mat4,
    is_parallel: bool,
    /// The pixels of 1 m, at a depth of 1 m in a view with perspective.
    pixels: f32,
}

impl Sizes {
    /// For a mirrored `view` and its `projection`, on a picture with so many `columns`. It may have
    /// another shape than the frame, as half of an odd size is rounded up.
    pub fn new(view: &Mat4, projection: &Mat4, columns: u32) -> Self {
        Self {
            view: *view,
            is_parallel: is_parallel(projection),
            pixels: projection.x_axis.x.abs() * columns as f32 / 2.,
        }
    }

    /// The pixels from side to side of a ball.
    pub fn of(&self, ball: &Bounds) -> f32 {
        let (center, radius) = (self.view.transform_point3(ball.center), ball.radius);
        if self.is_parallel {
            return 2. * radius * self.pixels;
        }
        let (aside, depth) = (center.x, -center.z);
        // It may be around the eye.
        if depth <= radius {
            return f32::INFINITY;
        }
        // Between the two rays that touch the ball from left and right. Aside of the middle of the
        // picture it is wider than its radius over its depth says.
        let squared = depth * depth - radius * radius;
        2. * radius * self.pixels * (squared + aside * aside).sqrt() / squared
    }
}

/// What the water of a frame can mirror. Whoever draws into the mirrored view cuts by it.
#[derive(Clone, Copy, Debug)]
pub struct MirroredPart {
    /// The space whose mirror image can be seen in the water.
    pub frustum: Frustum,
    /// The height of the water. What lies under it is not mirrored.
    pub height: f32,
}

impl MirroredPart {
    /// Whether the water can show a thing.
    #[must_use]
    pub fn shows(&self, bounds: &Bounds) -> bool {
        bounds.center.y + bounds.half_size.y >= self.height
            && self.frustum.intersects_sphere(bounds.center, bounds.radius)
    }

    /// For flat `pieces` of water at one height, with the steepest slope of their ripples and their
    /// greatest roughness, in a frame of `size` pixels.
    pub(crate) fn of(
        (view, projection): (&Mat4, &Mat4),
        (steepest, roughness): (f32, f32),
        pieces: &[Bounds],
        size: (u32, u32),
    ) -> Option<Self> {
        let height = pieces.first()?.center.y;
        let projection = guarded(projection);
        let reflected = projection * *view * flip(height);
        if is_parallel(&projection) {
            // A ripple moves the lookup by more the farther the mirrored thing is, without a
            // bound as the angle of a perspective view gives it.
            return Some(Self {
                frustum: Frustum::from_view_proj(&reflected),
                height,
            });
        }
        let (low, high) = covered(&reflected, pieces)?;
        let margin = margin(&projection, steepest, roughness) + beside(size);
        let low = (low - margin).max(Vec2::NEG_ONE);
        let high = (high + margin).min(Vec2::ONE);
        Some(Self {
            frustum: Frustum::from_view_proj(&(cut_to(low, high) * reflected)),
            height,
        })
    }
}

/// Mirrors at a plane of this height.
pub(super) fn flip(height: f32) -> Mat4 {
    Mat4::from_translation(Vec3::Y * (2. * height)) * Mat4::from_scale(Vec3::new(1., -1., 1.))
}

/// The projection of the mirrored view: that of the camera with the guard band.
pub(super) fn guarded(projection: &Mat4) -> Mat4 {
    Mat4::from_scale(Vec3::new(1. / GUARD, 1. / GUARD, 1.)) * *projection
}

/// Makes the rectangle from `low` to `high` the whole picture.
fn cut_to(low: Vec2, high: Vec2) -> Mat4 {
    let middle = (low + high) / 2.;
    let half = ((high - low) / 2.).max(Vec2::splat(1e-4));
    Mat4::from_cols(
        Vec4::X / half.x,
        Vec4::Y / half.y,
        Vec4::Z,
        Vec4::new(-middle.x / half.x, -middle.y / half.y, 0., 1.),
    )
}

/// The rectangle around the pieces in the picture, or `None` if all are behind the camera. What
/// lies in the water's plane is at the same place in the mirrored view and in that of the camera.
fn covered(reflected: &Mat4, pieces: &[Bounds]) -> Option<(Vec2, Vec2)> {
    let mut low = Vec2::INFINITY;
    let mut high = Vec2::NEG_INFINITY;
    for corner in pieces.iter().flat_map(|piece| in_front(reflected, piece)) {
        let place = Vec2::new(corner.x, corner.y) / corner.w;
        low = low.min(place);
        high = high.max(place);
    }
    (low.x <= high.x).then_some((low, high))
}

/// The corners of the part of a flat piece that is before the camera.
fn in_front(reflected: &Mat4, piece: &Bounds) -> Vec<Vec4> {
    const NEAR: f32 = 1e-3;
    let corners = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)].map(|(x, z)| {
        let corner = piece.center + piece.half_size * Vec3::new(x, 0., z);
        *reflected * corner.extend(1.)
    });
    let next = corners.iter().cycle().skip(1);
    let sides = corners.iter().zip(next);
    // Where a side goes from before the camera to behind it, it is cut.
    let cuts = sides
        .filter(|(a, b)| (a.w >= NEAR) != (b.w >= NEAR))
        .map(|(a, b)| a.lerp(*b, (NEAR - a.w) / (b.w - a.w)));
    let before = corners.iter().copied().filter(|a| a.w >= NEAR);
    before.chain(cuts).collect()
}

/// Whether all rays of a view go the same way, as those of an orthographic camera do.
fn is_parallel(projection: &Mat4) -> bool {
    projection.row(3).truncate() == Vec3::ZERO
}

/// The sides of the mirrored picture of a frame of this size.
pub(super) fn half_of((width, height): (u32, u32)) -> (u32, u32) {
    (width.div_ceil(2).max(1), height.div_ceil(2).max(1))
}

/// How far a lookup reaches beside its place for what lies between two pixels of the mirrored
/// picture of a frame of `size` pixels: one pixel of it for the filter. Half of one more is for the
/// shift of temporal smoothing, which is up to half a pixel of the frame.
fn beside(size: (u32, u32)) -> Vec2 {
    let (width, height) = half_of(size);
    // The picture goes from -1 to 1.
    1.5 * 2. / Vec2::new(width as f32, height as f32)
}

/// How far beside its own place a pixel of the water looks into the mirrored picture, at most.
fn margin(projection: &Mat4, steepest: f32, roughness: f32) -> Vec2 {
    let focal = Vec2::new(projection.x_axis.x, projection.y_axis.y).abs();
    // A tilted normal turns the mirrored ray by twice its angle. Seen from the mirrored eye the
    // place that it meets is turned by less. The turn counts most in the corner of the picture.
    let turn = 2. * steepest.atan();
    let corner = focal.recip().length();
    let angle = corner.atan() + turn;
    if angle >= WIDEST {
        // Such a ray can come from anywhere in the picture, which goes from -1 to 1.
        return Vec2::splat(2.);
    }
    let turned = angle.tan() - corner;
    let blur = 2. * BLUR * roughness.clamp(0., 1.).powi(2);
    let shape = Vec2::new(focal.x / focal.y, 1.);
    turned * focal + blur * shape
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::{proj::directx, view::look_at_mat4};

    const EYE: Vec3 = Vec3::new(0., 3., 10.);

    fn camera() -> (Mat4, Mat4) {
        let view = look_at_mat4(EYE, Vec3::new(0., 1., -20.), Vec3::Y);
        (view, directx::perspective(1., 16. / 9., 0.1, 2000.))
    }

    fn sheet(center: Vec3, half: f32) -> Bounds {
        let half_size = Vec3::new(half, 0., half);
        Bounds {
            center,
            half_size,
            radius: half_size.length(),
        }
    }

    const SIZE: (u32, u32) = (480, 270);

    fn part(ripples: f32, pieces: &[Bounds]) -> Option<MirroredPart> {
        let (view, projection) = camera();
        MirroredPart::of(
            (&view, &projection),
            (STEEPEST * ripples, 0.1),
            pieces,
            SIZE,
        )
    }

    /// The whole mirrored view, as it was drawn before.
    fn whole() -> Frustum {
        let (view, projection) = camera();
        Frustum::from_view_proj(&(guarded(&projection) * view * flip(0.)))
    }

    #[test]
    fn req_rnd_093_a_far_pond_mirrors_what_stands_over_it_alone() {
        let part = part(1., &[sheet(Vec3::new(0., 0., -40.), 5.)]).expect("in the view");
        let tree = |x: f32, y: f32| sheet(Vec3::new(x, y, -60.), 1.);
        assert!(part.shows(&tree(0., 3.)), "behind the pond");
        for beside in [tree(-25., 3.), tree(25., 3.), tree(0., 30.)] {
            assert!(whole().intersects_sphere(beside.center, beside.radius));
            assert!(!part.shows(&beside), "{:?}", beside.center);
        }
        assert!(!part.shows(&tree(0., -3.)), "under the water");
    }

    // The lookup of `level_water.wgsl`, with a normal tilted as far as the ripples can.
    #[test]
    fn req_rnd_093_a_ripple_never_looks_past_the_part_that_is_drawn() {
        let ponds = [
            sheet(Vec3::new(0., 0., -40.), 5.),
            sheet(Vec3::new(-9., 0., -8.), 4.),
            sheet(Vec3::new(0., 0., 0.), 30.),
        ];
        let mut looks = 0;
        for (pond, ripples) in ponds.iter().flat_map(|p| [0., 1., 2.].map(|r| (p, r))) {
            let part = part(ripples, &[*pond]).expect("in the view");
            for i in 0..20 * 20 * 16 * 3 {
                let step = |n: i32| f32::from(i16::try_from(n).expect("small"));
                let across = Vec3::new(step(i % 20) / 9.5 - 1., 0., step(i / 20 % 20) / 9.5 - 1.);
                let p = pond.center + pond.half_size * across;
                let turn = step(i / 400 % 16) * std::f32::consts::TAU / 16.;
                let slope = STEEPEST * ripples;
                let normal = Vec3::new(turn.cos() * slope, 1., turn.sin() * slope).normalize();
                let ray = (p - EYE).normalize().reflect(normal);
                let seen = p + ray * [2., 30., 900.][usize::try_from(i / 6400).expect("small")];
                let is_drawn = part.frustum.contains_point(seen);
                let was_drawn = whole().contains_point(seen);
                looks += i32::from(was_drawn);
                assert!(is_drawn || !was_drawn, "{ripples}: {p} to {seen}");
            }
        }
        assert!(looks > 20_000, "{looks} looks");
    }

    // The lookup of `water_wind.wgsl` at its steepest: the waves and the small ripples on them.
    #[test]
    fn req_rnd_164_the_strongest_wind_never_looks_past_the_part_that_is_drawn() {
        use crate::water::wind::{mean_square_slope, STEEPEST_WAVES, WIDEST_TILT};
        let pond = sheet(Vec3::new(-20., 0., -60.), 4.);
        let mut beside = 0;
        for (speed, gusts) in [(1.5, 0.), (3., 0.6), (25., 1.)] {
            let wind = crate::WaterWind {
                speed,
                gusts,
                open_water: 1e5,
                ..Default::default()
            };
            let (view, projection) = camera();
            let steepest = (wind.steepest(1.), 0.1);
            let part =
                MirroredPart::of((&view, &projection), steepest, &[pond], SIZE).expect("seen");
            let along = (0.5 * mean_square_slope(speed * (1. + gusts))).sqrt();
            for i in 0..4 * 64 * 32 * 3 {
                let step = |n: i32| f32::from(i16::try_from(n).expect("small"));
                let corner = [(-1., -1.), (1., -1.), (1., 1.), (-1., 1.)][i as usize % 4];
                let p = pond.center + pond.half_size * Vec3::new(corner.0, 0., corner.1);
                let turn = step(i / 4 % 64) * std::f32::consts::TAU / 64.;
                let slope = STEEPEST_WAVES * along;
                let normal = Vec3::new(turn.cos() * slope, 1., turn.sin() * slope).normalize();
                let incident = (p - EYE).normalize();
                let tilt = (step(i / 256 % 32) / 15.5 - 1.) * WIDEST_TILT * along;
                let toward = Vec3::new(-incident.x, 0., -incident.z).normalize();
                let mut ray = incident.reflect((normal + toward * tilt).normalize());
                ray.y = ray.y.abs();
                let seen = p + ray * [2., 30., 900.][usize::try_from(i / 8192).expect("small")];
                let was_drawn = whole().contains_point(seen);
                assert!(
                    part.frustum.contains_point(seen) || !was_drawn,
                    "{speed}: {seen}"
                );
                let of_old = (2. * STEEPEST, 0.1);
                let of_old = MirroredPart::of((&view, &projection), of_old, &[pond], SIZE);
                let of_old = of_old.expect("seen").frustum.contains_point(seen);
                beside += i32::from(was_drawn && !of_old);
            }
        }
        assert!(
            beside > 1000,
            "{beside} looks past the cut of water without a wind"
        );
    }

    // The same turn moves a slanting ray by more. As the slope of the ray, and not as a part of the
    // picture, the room grows with the angle until it is the whole view.
    #[test]
    fn req_rnd_093_the_room_for_ripples_never_gets_smaller_in_a_wider_lens() {
        // Ripples of strength 0.1, 1 and 2, and the waves of a strong wind.
        for steepest in [0.1 * STEEPEST, STEEPEST, 2. * STEEPEST, 0.3] {
            let mut before = Vec2::ZERO;
            for degrees in 10_u8..179 {
                let angle = f32::from(degrees).to_radians();
                let projection = guarded(&directx::perspective(angle, 16. / 9., 0.1, 2000.));
                let room = margin(&projection, steepest, 0.);
                let slope = room / Vec2::new(projection.x_axis.x, projection.y_axis.y);
                let is_whole = room.min_element() >= 2.;
                assert!(
                    is_whole || slope.cmpgt(before).all(),
                    "{degrees} degrees: {slope}"
                );
                before = slope;
            }
        }
    }

    // Near the edge of the water a lookup reads the pixel beside it, too, whatever its size is.
    #[test]
    fn req_rnd_093_the_filter_never_reads_past_the_part_that_is_drawn() {
        let (view, projection) = camera();
        let pond = sheet(Vec3::new(0., 0., -40.), 5.);
        for size in [(480, 270), (1920, 1080), (101, 57)] {
            let part = MirroredPart::of((&view, &projection), (0., 0.), &[pond], size);
            let part = part.expect("in the view");
            let reflected = guarded(&projection) * view * flip(0.);
            let (low, high) = covered(&reflected, &[pond]).expect("in the view");
            let (width, height) = half_of(size);
            let pixel = 2. / Vec2::new(width as f32, height as f32);
            let far = |place: Vec2| reflected.inverse().project_point3(place.extend(0.9));
            for (corner, away) in [(low, -pixel), (high, pixel)] {
                assert!(part.frustum.contains_point(far(corner + away)));
                assert!(!part.frustum.contains_point(far(corner + 3. * away)));
            }
        }
    }

    #[test]
    fn req_rnd_093_parallel_rays_have_the_whole_mirrored_view() {
        let (view, _) = camera();
        let projection = directx::orthographic(-20., 20., -11., 11., 0.1, 200.);
        let pond = sheet(Vec3::new(0., 0., -4.), 0.5);
        let part = MirroredPart::of((&view, &projection), (0., 0.), &[pond], SIZE);
        let part = part.expect("in the view").frustum;
        let whole = Frustum::from_view_proj(&(guarded(&projection) * view * flip(0.)));
        let aside = Vec3::new(18., 1., -20.);
        assert!(whole.contains_point(aside) && part.contains_point(aside));
    }

    #[test]
    fn req_rnd_093_a_thing_has_its_size_on_the_mirrored_picture() {
        let (view, projection) = camera();
        let sizes = Sizes::new(&(view * flip(0.)), &guarded(&projection), 960);
        let ahead = Vec3::new(0., 1., -20.) - EYE;
        let across = |far: f32, radius: f32| {
            let mut center = EYE + ahead.normalize() * far;
            center.y *= -1.;
            sizes.of(&Bounds {
                center,
                radius,
                half_size: Vec3::splat(radius),
            })
        };
        // The camera sees 1 radian from top to bottom, and the view has a guard band.
        let expected = 540. / (100. * 2. * 0.5_f32.tan() * GUARD);
        assert!((across(100., 0.5) - expected).abs() < 1e-2, "{expected}");
        assert_eq!(across(1., 2.), f32::INFINITY, "the eye is in it");
    }

    // The widths of the picture, from the rays that touch the ball.
    #[test]
    fn req_rnd_093_a_thing_is_wider_at_the_side_of_the_picture() {
        let projection = guarded(&directx::perspective(1., 16. / 9., 0.1, 2000.));
        let sizes = Sizes::new(&Mat4::IDENTITY, &projection, 240);
        for (x, z, radius) in [(0., -90., 0.8_f32), (90., -90., 0.8), (-120., -80., 3.)] {
            let width = |ball: Vec3| {
                let turn = (radius / ball.length()).asin();
                let middle = (ball.x / -ball.z).atan();
                let [left, right] = [middle - turn, middle + turn].map(f32::tan);
                (right - left) * projection.x_axis.x * 240. / 2.
            };
            let center = Vec3::new(x, 0., z);
            let half_size = Vec3::splat(radius);
            let seen = sizes.of(&Bounds {
                center,
                radius,
                half_size,
            });
            assert!(
                (seen / width(center) - 1.).abs() < 1e-3,
                "{seen} at {center}"
            );
        }
    }

    #[test]
    fn req_rnd_093_parallel_rays_show_a_thing_in_one_size_everywhere() {
        let projection = guarded(&directx::orthographic(-400., 400., -250., 250., 0.1, 900.));
        let sizes = Sizes::new(&Mat4::IDENTITY, &projection, 240);
        let across = |radius: f32, z: f32| {
            let center = Vec3::new(30., 0., z);
            let half_size = Vec3::splat(radius);
            sizes.of(&Bounds {
                center,
                radius,
                half_size,
            })
        };
        for radius in [0.9, 1.1, 9.] {
            let expected = 2. * radius * 240. / (800. * GUARD);
            for z in [-0.5, -50., -500.] {
                assert!(
                    (across(radius, z) - expected).abs() < 1e-3,
                    "{radius} m at {z}"
                );
            }
        }
    }

    #[test]
    fn req_rnd_093_water_under_the_camera_mirrors_and_water_behind_it_does_not() {
        let ahead = sheet(Vec3::new(0., 5., -60.), 1.);
        let around = part(1., &[sheet(EYE * Vec3::new(1., 0., 1.), 200.)]);
        assert!(around.expect("in the view").shows(&ahead));
        assert!(part(1., &[sheet(Vec3::new(0., 0., 60.), 5.)]).is_none());
        assert!(part(1., &[]).is_none());
    }
}
