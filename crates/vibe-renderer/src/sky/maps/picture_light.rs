//! What a picture of the sky gives as light: how bright its sun is, and the illuminance that
//! the rest of it gives a horizontal surface (ADR-0040, REQ-RND-049).
//!
//! A picture of the sky is seldom calibrated: its values are relative, and its sun is a few
//! texels that hold most of its light. The sun of a scene is its directional light, so the
//! sun of the picture is cut off where the picture lights surfaces, and the rest is scaled to
//! the illuminance that the scene asks for.

/// The light of a picture of the sky, in the values of the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureLight {
    /// The luminance above which a texel counts as the sun: `SUN_FACTOR` times the median of
    /// the texels above the horizon. Texels are cut off there.
    pub sun_limit: f32,
    /// The illuminance that the texels above the horizon give a horizontal surface, each cut
    /// off at `sun_limit`.
    pub horizontal: f32,
}

/// How much brighter than the median of the sky a texel of the sun is at least. A clear or
/// partly cloudy sky is within a factor of about 30 of its median, also in its brightest
/// clouds and around the sun, while the sun is about 10⁵ times brighter than the sky.
const SUN_FACTOR: f32 = 64.0;

const LUMINANCE: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// Measures a picture of all directions (equirectangular, `width` texels wide, rows of red,
/// green and blue from the top).
#[must_use]
pub fn measure(width: usize, pixels: &[f32]) -> PictureLight {
    let (luminance, sun_limit) = luminances(width, pixels);
    let height = luminance.len() / width.max(1);
    let mut horizontal = 0.0_f64;
    for (row, texels) in luminance.chunks_exact(width.max(1)).enumerate() {
        // The angle from the zenith in the middle of the row, and the solid angle of a texel.
        let theta = (row as f64 + 0.5) / height as f64 * std::f64::consts::PI;
        if theta.cos() <= 0.0 {
            break;
        }
        let solid_angle = std::f64::consts::TAU / width as f64 * std::f64::consts::PI
            / height as f64
            * theta.sin();
        let row_light: f64 = texels.iter().map(|&l| f64::from(l.min(sun_limit))).sum();
        horizontal += row_light * theta.cos() * solid_angle;
    }
    PictureLight {
        sun_limit,
        horizontal: horizontal as f32,
    }
}

/// Linear luminances and the same cutoff for clipping and sun detection.
pub(super) fn luminances(width: usize, pixels: &[f32]) -> (Vec<f32>, f32) {
    let luminance: Vec<f32> = pixels
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| (0..3).map(|c| finite(p[c]) * LUMINANCE[c]).sum())
        .collect();
    let height = luminance.len() / width.max(1);
    let upper = &luminance[..width * height.div_ceil(2)];
    let sun_limit = SUN_FACTOR * median(upper);
    (luminance, sun_limit)
}

fn finite(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

fn median(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    let middle = sorted.len() / 2;
    let (_, value, _) = sorted.select_nth_unstable_by(middle, f32::total_cmp);
    *value
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sky of the same luminance everywhere gives a horizontal surface pi times it.
    #[test]
    fn a_uniform_sky_gives_pi_times_its_luminance() {
        let (width, height) = (256, 128);
        let pixels = vec![2.0; width * height * 3];
        let light = measure(width, &pixels);
        assert!((light.horizontal - 2.0 * std::f32::consts::PI).abs() < 0.01);
        assert_eq!(light.sun_limit, 2.0 * SUN_FACTOR);
    }

    /// A small and very bright sun is cut off, and adds little: here 16 texels of 64 times
    /// the sky, about a tenth of its light, where they would add 100 times it.
    #[test]
    fn the_sun_of_a_picture_is_cut_off() {
        let (width, height) = (256, 128);
        let mut pixels = vec![1.0; width * height * 3];
        for x in 100..104 {
            for y in 30..34 {
                let at = (y * width + x) * 3;
                pixels[at..at + 3].copy_from_slice(&[1e5; 3]);
            }
        }
        let light = measure(width, &pixels);
        assert!(light.horizontal < 1.15 * std::f32::consts::PI, "{light:?}");
    }
}
