//! Halton jitter sequence generation for TAA.
//!
//! This module provides functions for generating sub-pixel jitter offsets using
//! the Halton sequence, which provides well-distributed samples for temporal
//! anti-aliasing.

use glam::Mat4;

/// How many places inside a pixel temporal smoothing samples, one in each frame, before they repeat.
///
/// A prime number: smoothing takes a difference that comes back after exactly one round for a
/// thing that the samples miss. Lights that blink, and pictures that change, often repeat after 2,
/// 4, 8 or 16 frames, and must not be taken for that (ADR-0186). `shaders/temporal.wgsl` has the
/// same number.
pub const SAMPLE_PLACES: u32 = 17;

/// Generates a Halton sequence value for low-discrepancy sampling.
///
/// The Halton sequence provides well-distributed samples that minimize
/// clustering, making it ideal for temporal jittering.
///
/// # Arguments
///
/// * `index` - The sample index (1-based)
/// * `base` - The prime number base (2 and 3 are commonly used)
///
/// # Returns
///
/// A value in the range [0, 1).
#[inline]
#[must_use]
pub fn halton(index: u32, base: u32) -> f32 {
    let mut f = 1.0;
    let mut r = 0.0;
    let mut i = index;
    while i > 0 {
        f /= base as f32;
        r += f * (i % base) as f32;
        i /= base;
    }
    r
}

/// Generates a 2D jitter offset using Halton(2,3) sequence.
///
/// Returns an offset in the range [-0.5, 0.5] for each axis.
///
/// # Arguments
///
/// * `frame` - The current frame number
/// * `num_samples` - Total number of samples in the sequence
///
/// # Returns
///
/// A 2D jitter offset in pixels.
#[inline]
#[must_use]
pub fn get_jitter_offset(frame: u32, num_samples: u32) -> [f32; 2] {
    let idx = (frame % num_samples) + 1; // Halton is 1-indexed
    [halton(idx, 2) - 0.5, halton(idx, 3) - 0.5]
}

/// Applies jitter offset to a projection matrix.
///
/// This modifies the projection matrix to offset the rendered image by a
/// sub-pixel amount, enabling temporal supersampling. The offset is the same at
/// every depth, with and without perspective.
///
/// # Arguments
///
/// * `proj` - The projection matrix to modify (modified in place)
/// * `jitter` - The jitter offset in pixels
/// * `width` - Screen width in pixels
/// * `height` - Screen height in pixels
///
/// # Example
///
/// ```ignore
/// let jitter = get_jitter_offset(frame, 8);
/// let mut proj = camera.projection_matrix(width as f32 / height as f32);
/// apply_jitter_to_projection(&mut proj, jitter, width as f32, height as f32);
/// ```
pub fn apply_jitter_to_projection(proj: &mut Mat4, jitter: [f32; 2], width: f32, height: f32) {
    // From pixels to the picture, which goes from -1 to 1.
    let jitter_x = jitter[0] * 2.0 / width;
    let jitter_y = jitter[1] * 2.0 / height;

    // The picture is clip.xy / clip.w, so the offset of the picture is the same everywhere
    // when clip.xy changes by the offset times clip.w. The last number of each column is what
    // it adds to clip.w: the depth with perspective, and always 1 without it.
    let mut columns = proj.to_cols_array_2d();
    for [x, y, _, w] in &mut columns {
        *x -= jitter_x * *w;
        *y -= jitter_y * *w;
    }
    *proj = Mat4::from_cols_array_2d(&columns);
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::proj::directx;
    use glam::{Vec2, Vec3};

    #[test]
    fn test_halton_sequence() {
        // Halton(1, 2) = 1/2 = 0.5
        assert!((halton(1, 2) - 0.5).abs() < 0.0001);
        // Halton(2, 2) = 1/4 = 0.25
        assert!((halton(2, 2) - 0.25).abs() < 0.0001);
        // Halton(3, 2) = 1/2 + 1/4 = 0.75
        assert!((halton(3, 2) - 0.75).abs() < 0.0001);

        // Halton(1, 3) = 1/3 ~ 0.333
        assert!((halton(1, 3) - 1.0 / 3.0).abs() < 0.0001);
        // Halton(2, 3) = 2/3 ~ 0.667
        assert!((halton(2, 3) - 2.0 / 3.0).abs() < 0.0001);
    }

    #[test]
    fn test_jitter_offset_range() {
        for i in 0..16 {
            let jitter = get_jitter_offset(i, 8);
            assert!(jitter[0] >= -0.5 && jitter[0] < 0.5);
            assert!(jitter[1] >= -0.5 && jitter[1] < 0.5);
        }
    }

    #[test]
    fn test_apply_jitter_to_projection() {
        let mut proj = directx::perspective(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        let original = proj;

        apply_jitter_to_projection(&mut proj, [0.0, 0.0], 1920.0, 1080.0);

        // Zero jitter should not change the matrix (within floating point precision)
        for i in 0..4 {
            for j in 0..4 {
                assert!(
                    (proj.col(i)[j] - original.col(i)[j]).abs() < 0.0001,
                    "Matrix changed with zero jitter at ({i}, {j})"
                );
            }
        }
    }

    /// The offset that the former code added to a perspective projection, whose pictures must
    /// not change.
    fn added_to_the_third_column(mut proj: Mat4, jitter: [f32; 2], size: [f32; 2]) -> Mat4 {
        proj.z_axis.x += jitter[0] * 2.0 / size[0];
        proj.z_axis.y += jitter[1] * 2.0 / size[1];
        proj
    }

    // REQ-RND-021, criterion 7
    #[test]
    fn req_rnd_021_a_perspective_projection_is_the_same_in_every_bit() {
        let proj = directx::perspective(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        for frame in 0..16 {
            let jitter = get_jitter_offset(frame, 16);
            let mut moved = proj;
            apply_jitter_to_projection(&mut moved, jitter, 1920.0, 1080.0);
            let expected = added_to_the_third_column(proj, jitter, [1920.0, 1080.0]);
            let bits = |matrix: Mat4| matrix.to_cols_array().map(f32::to_bits);
            assert_eq!(bits(moved), bits(expected), "frame {frame}");
        }
    }

    /// How far, in pixels, `jitter` moves the picture of a point that is `depth` away.
    fn offset_at(depth: f32, proj: Mat4, jitter: [f32; 2], size: Vec2) -> Vec2 {
        let mut moved = proj;
        apply_jitter_to_projection(&mut moved, jitter, size.x, size.y);
        let point = Vec3::new(0.3, -0.2, -depth);
        let shown = |proj: Mat4| proj.project_point3(point).truncate() * size / 2.0;
        shown(proj) - shown(moved)
    }

    // REQ-RND-021, criterion 7
    #[test]
    fn req_rnd_021_the_offset_is_the_same_part_of_a_pixel_at_every_depth() {
        let size = Vec2::new(480.0, 270.0);
        let perspective =
            directx::perspective(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 1000.0);
        let flat = directx::orthographic(-8.0, 8.0, -4.5, 4.5, 0.1, 1000.0);
        for frame in 0..16 {
            let jitter = get_jitter_offset(frame, 16);
            let near_expected = |offset: Vec2| offset.abs_diff_eq(Vec2::from(jitter), 1e-3);
            for depth in [1.0, 30.0, 900.0] {
                let offsets = [perspective, flat].map(|proj| offset_at(depth, proj, jitter, size));
                assert!(
                    offsets.into_iter().all(near_expected),
                    "{offsets:?} pixels in place of {jitter:?} at a depth of {depth}"
                );
            }
        }
    }
}
