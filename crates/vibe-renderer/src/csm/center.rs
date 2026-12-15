//! The place that the shadow maps of the sun are centred on (REQ-RND-058).

use glam::{Mat4, Vec3};

use crate::objects::Bounds;

/// The place that the cascades of the sun are centred on.
///
/// A camera in perspective sees from its position, and the nearest surfaces need the finest
/// shadows, so the cascades are centred there. An orthographic camera draws the same picture
/// from any distance behind what it shows: its cascades are centred on its axis, in the middle
/// of the depths that the bounds of the objects in its view span, or at its near plane when
/// its view contains none. The bounds count whole, also where they reach beyond the view, so
/// that the centre does not depend on how far back the camera stands.
#[must_use]
pub fn cascade_center(
    view: Mat4,
    projection: Mat4,
    position: Vec3,
    objects: impl Iterator<Item = Bounds>,
) -> Vec3 {
    // The last row of a perspective projection makes w the depth; that of an orthographic
    // one keeps w at 1.
    if projection.w_axis.w == 0.0 {
        return position;
    }
    let (low, high) = view_box(projection);
    let (near, far) = (-high.z, -low.z);
    let mut depths: Option<(f32, f32)> = None;
    for bounds in objects {
        let place = view.transform_point3(bounds.center);
        let r = bounds.radius;
        let outside = (place.x + r < low.x || place.x - r > high.x)
            || (place.y + r < low.y || place.y - r > high.y)
            || (-place.z + r < near || -place.z - r > far);
        if outside {
            continue;
        }
        let (first, last) = (-place.z - r, -place.z + r);
        depths = Some(depths.map_or((first, last), |(a, b)| (a.min(first), b.max(last))));
    }
    let depth = depths.map_or(near, |(first, last)| first.midpoint(last));
    let middle = low.midpoint(high);
    view.inverse()
        .transform_point3(Vec3::new(middle.x, middle.y, -depth))
}

/// The corners of the box that an orthographic projection shows, in the space of the view.
fn view_box(projection: Mat4) -> (Vec3, Vec3) {
    let inverse = projection.inverse();
    let corner = |x: f32, y: f32, z: f32| inverse.project_point3(Vec3::new(x, y, z));
    let (a, b) = (corner(-1.0, -1.0, 0.0), corner(1.0, 1.0, 1.0));
    (a.min(b), a.max(b))
}

#[cfg(test)]
mod tests {
    use glam::camera::rh::proj::directx;
    use glam::camera::rh::view::look_to_mat4;

    use super::*;

    /// A view from `eye` straight down, 20 units wide and 10 high, to a depth of 500.
    fn top_view(eye: Vec3) -> (Mat4, Mat4) {
        let view = look_to_mat4(eye, Vec3::NEG_Y, Vec3::NEG_Z);
        let projection = directx::orthographic(-10.0, 10.0, -5.0, 5.0, 0.1, 500.0);
        (view, projection)
    }

    fn floor() -> Bounds {
        Bounds {
            center: Vec3::ZERO,
            radius: 20.0,
        }
    }

    #[test]
    fn req_rnd_058_a_camera_in_perspective_is_its_own_centre() {
        let eye = Vec3::new(1.0, 30.0, 2.0);
        let view = look_to_mat4(eye, Vec3::NEG_Y, Vec3::NEG_Z);
        let projection = directx::perspective(1.0, 1.5, 0.1, 500.0);
        let center = cascade_center(view, projection, eye, [floor()].into_iter());
        assert_eq!(center, eye);
    }

    #[test]
    fn req_rnd_058_an_orthographic_camera_is_centred_where_its_view_meets_the_scene() {
        for height in [10.0, 200.0] {
            let eye = Vec3::new(3.0, height, -4.0);
            let (view, projection) = top_view(eye);
            let center = cascade_center(view, projection, eye, [floor()].into_iter());
            assert!(
                center.abs_diff_eq(Vec3::new(3.0, 0.0, -4.0), 1e-3),
                "{height}: {center}"
            );
        }
    }

    #[test]
    fn req_rnd_058_objects_outside_the_view_do_not_count() {
        let eye = Vec3::new(0.0, 100.0, 0.0);
        let (view, projection) = top_view(eye);
        let aside = Bounds {
            center: Vec3::new(50.0, 60.0, 0.0),
            radius: 1.0,
        };
        let objects = [floor(), aside].into_iter();
        let center = cascade_center(view, projection, eye, objects);
        assert!(center.abs_diff_eq(Vec3::ZERO, 1e-3), "{center}");
        let nothing = cascade_center(view, projection, eye, [aside].into_iter());
        assert!(
            nothing.abs_diff_eq(Vec3::new(0.0, 99.9, 0.0), 1e-3),
            "{nothing}"
        );
    }
}
