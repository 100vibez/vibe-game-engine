//! The lens of the camera: how large the blur of things out of focus is (REQ-RND-099,
//! ADR-0179).

use glam::Mat4;

/// The height of the picture on the sensor of the camera, in metres: that of 35 mm film.
const SENSOR_HEIGHT: f32 = 0.024;
/// The focus when the number is none.
const FOCUS: f32 = 5.0;
/// The aperture when the number is none.
const APERTURE: f32 = 2.8;
/// The largest blur, as a part of the height of the picture, that the passes can gather.
const MOST_BLUR: f32 = 0.08;

/// What the lens of a camera is set to in a frame.
///
/// A value outside of what a lens can do takes the nearest one that it can. One that is not a
/// number is the default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensSettings {
    /// How far from the camera, along its view, things are sharp. In metres.
    pub focus_distance: f32,
    /// The f-number: the focal length divided by the width of the opening.
    pub aperture: f32,
    /// The largest diameter of the blur, as a part of the height of the picture.
    pub largest_blur: f32,
}

impl LensSettings {
    /// The largest diameter of the blur unless a game sets another: 4 % of the height.
    pub const LARGEST_BLUR: f32 = 0.04;

    /// The blur that these settings give in a view with the perspective `projection`.
    #[must_use]
    pub fn blur(&self, projection: &Mat4) -> LensBlur {
        let number = |value: f32, default: f32| if value.is_nan() { default } else { value };
        // Half of the sensor over the tangent of half the view.
        let length = SENSOR_HEIGHT / 2.0 * projection.y_axis.y.max(1e-3);
        // Nearer than twice its focal length, a lens would show things larger than they are.
        let focus = number(self.focus_distance, FOCUS).clamp(2.0 * length, 1e6);
        let aperture = number(self.aperture, APERTURE).clamp(0.5, 1e6);
        let largest = number(self.largest_blur, Self::LARGEST_BLUR).clamp(0.0, MOST_BLUR);
        LensBlur {
            far: length / aperture * length / (focus - length) / SENSOR_HEIGHT,
            focus,
            largest,
        }
    }
}

/// How large the blur is at each distance.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LensBlur {
    /// The diameter infinitely far away, as a part of the height of the picture, before the
    /// limit.
    pub far: f32,
    /// The distance that is sharp, in metres.
    pub focus: f32,
    /// The largest diameter, as a part of the height of the picture.
    pub largest: f32,
}

impl LensBlur {
    /// The diameter of the disc that a point becomes at `distance` metres along the view, as a
    /// part of the height of the picture.
    #[must_use]
    pub fn diameter_at(&self, distance: f32) -> f32 {
        let blur = self.far * ((distance - self.focus) / distance).abs();
        blur.min(self.largest)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Camera;

    fn blur(degrees: f32, focus_distance: f32, aperture: f32) -> LensBlur {
        let settings = LensSettings {
            focus_distance,
            aperture,
            largest_blur: LensSettings::LARGEST_BLUR,
        };
        settings.blur(&Camera::perspective(degrees, 0.1, 100.0).projection_matrix(1.5))
    }

    // REQ-RND-099, criterion 2: worked by hand from A · f · |z − s| / (z · (s − f)).
    #[test]
    fn req_rnd_099_the_blur_is_that_of_a_real_lens() {
        // 60 degrees on 24 mm is a lens of 20.785 mm, which f/2.8 opens by 7.423 mm.
        let wide = blur(60.0, 5.0, 2.8);
        let expected = 0.007_423 * 0.020_785 * 15.0 / (20.0 * (5.0 - 0.020_785)) / 0.024;
        assert!((wide.diameter_at(20.0) / expected - 1.0).abs() < 1e-3);
        assert_eq!(wide.diameter_at(5.0), 0.0);
        // Twice the f-number is half the blur.
        let closed = blur(60.0, 5.0, 5.6);
        assert!((closed.diameter_at(20.0) * 2.0 / expected - 1.0).abs() < 1e-3);
        // Things before the focus are blurred too, up to the limit.
        assert!(wide.diameter_at(2.0) > wide.diameter_at(3.0));
        assert_eq!(blur(20.0, 1.0, 1.4).diameter_at(100.0), 0.04);
    }

    // REQ-RND-099, criterion 8
    #[test]
    fn req_rnd_099_no_number_breaks_the_lens() {
        let numbers = [0.0, -3.0, 1e-30, 1e30, f32::INFINITY, f32::NEG_INFINITY];
        let pairs = numbers.map(|focus| numbers.map(|aperture| (focus, aperture)));
        for (focus, aperture) in pairs.into_iter().flatten() {
            for degrees in [0.01, 60.0, 179.0] {
                let lens = blur(degrees, focus, aperture);
                assert!(lens.far.is_finite() && lens.far >= 0.0, "{lens:?}");
                assert!(lens.focus.is_finite() && lens.focus > 0.0, "{lens:?}");
            }
        }
        let default = blur(60.0, FOCUS, APERTURE);
        assert_eq!(blur(60.0, f32::NAN, f32::NAN), default);
    }
}
