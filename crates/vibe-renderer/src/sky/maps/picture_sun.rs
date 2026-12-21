//! Position of a dominant solar disc in an HDR sky (ADR-0144).

use glam::{DVec3, Vec3};

use super::picture_light::luminances;

/// The dominant bright disc in an HDR sky before rotation and clipping (ADR-0144).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PictureSun {
    /// An unresolved picture or no peak above the sky cutoff.
    Missing,
    /// The brightest region is too wide or there is another bright region.
    Ambiguous,
    /// A unit vector towards the disc, with -Z at the middle of the picture.
    Direction(Vec3),
}

impl PictureSun {
    /// Finds the sun in equirectangular linear RGB, in complete rows from the top.
    /// Requires at least 256 columns and 128 rows. Accuracy depends on sampling.
    #[must_use]
    pub fn find(width: u32, rgb: &[f32]) -> Self {
        let w = width as usize;
        if w < 256 || !rgb.len().is_multiple_of(3) || !(rgb.len() / 3).is_multiple_of(w) {
            return Self::Missing;
        }
        let h = rgb.len() / 3 / w;
        if h < 128 {
            return Self::Missing;
        }
        let (light, limit) = luminances(w, rgb);
        let mut peak = 0;
        for (i, &value) in light.iter().enumerate() {
            if value > light[peak] {
                peak = i;
            }
        }
        if light[peak] <= limit {
            return Self::Missing;
        }
        let centre = ray(peak, w, h);
        let radius = (360. / w as f64)
            .hypot(180. / h as f64)
            .max(1.)
            .to_radians();
        let mut sum = DVec3::ZERO;
        for (i, &value) in light.iter().enumerate() {
            if value <= limit || value < light[peak] * 0.5 {
                continue;
            }
            let point = ray(i, w, h);
            if point.dot(centre) < radius.cos() {
                return Self::Ambiguous;
            }
            sum += point * (f64::from(value) * point.x.hypot(point.z));
        }
        Self::Direction(sum.normalize().as_vec3())
    }
}

/// Direction at the texel centre, before the rotation of the sky.
fn ray(index: usize, width: usize, height: usize) -> DVec3 {
    let u = ((index % width) as f64 + 0.5) / width as f64;
    // Opposite rows have exactly opposite latitudes, including at the horizon.
    let latitude = (height as f64 * 0.5 - ((index / width) as f64 + 0.5)) / height as f64;
    let (a, b) = ((u - 0.5) * std::f64::consts::TAU).sin_cos();
    let (y, flat) = (latitude * std::f64::consts::PI).sin_cos();
    DVec3::new(flat * a, y, -flat * b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_287_coarse_neighbours_across_the_seam_are_one_disc() {
        let mut pixels = vec![1.; 256 * 128 * 3];
        let index = 3 * (63 * 256 + 255);
        pixels[index..index + 6].fill(1000.);
        let PictureSun::Direction(sun) = PictureSun::find(256, &pixels) else {
            panic!("adjacent diagonal texels");
        };
        assert!(sun.distance(Vec3::Z) < 1e-5);
        // Outside the radius, just below and exactly at half the peak.
        pixels[..3].fill(499.);
        assert!(matches!(
            PictureSun::find(256, &pixels),
            PictureSun::Direction(_)
        ));
        pixels[..3].fill(500.);
        assert_eq!(PictureSun::find(256, &pixels), PictureSun::Ambiguous);
    }

    #[test]
    fn req_editor_287_missing_for_invalid_input_or_no_peak_above_the_cutoff() {
        let mut pixels = vec![1.; 256 * 128 * 3];
        pixels[..3].fill(64.);
        pixels[3..6].fill(f32::NAN);
        assert_eq!(PictureSun::find(256, &pixels), PictureSun::Missing);
        for width in [0, 128, 512] {
            assert_eq!(PictureSun::find(width, &pixels), PictureSun::Missing);
        }
        assert_eq!(PictureSun::find(256, &pixels[1..]), PictureSun::Missing);
    }
}
