//! Halton jitter sequence generation for TAA.
//!
//! This module provides functions for generating sub-pixel jitter offsets using
//! the Halton sequence, which provides well-distributed samples for temporal
//! anti-aliasing.

use glam::Mat4;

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
/// sub-pixel amount, enabling temporal supersampling.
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
    // Convert pixel offset to NDC (-1 to 1 range)
    let jitter_x = jitter[0] * 2.0 / width;
    let jitter_y = jitter[1] * 2.0 / height;

    // For a perspective projection matrix (column-major):
    //   clip.x = cols[0][0] * x + cols[2][0] * z
    //   clip.y = cols[1][1] * y + cols[2][1] * z
    //   clip.w = cols[2][3] * z = -z
    //
    // After perspective divide: ndc.x = clip.x / clip.w
    //
    // To add sub-pixel jitter in NDC space, we modify cols[2][0] and cols[2][1]:
    //   clip.x' = clip.x + jitter_x * z
    //   ndc.x' = (clip.x + jitter_x * z) / (-z) = ndc.x - jitter_x
    //
    // So we add the jitter to the 3rd column (index 2) of the projection matrix.
    let cols = proj.to_cols_array_2d();
    let mut new_cols = cols;
    new_cols[2][0] += jitter_x;
    new_cols[2][1] += jitter_y;
    *proj = Mat4::from_cols_array_2d(&new_cols);
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::camera::rh::proj::directx;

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

    #[test]
    fn test_apply_jitter_to_projection_modifies_z_column() {
        let mut proj = directx::perspective(std::f32::consts::FRAC_PI_4, 16.0 / 9.0, 0.1, 100.0);
        let original_z = proj.col(2);

        apply_jitter_to_projection(&mut proj, [0.5, 0.5], 1920.0, 1080.0);

        // Column 2 (z-column) should be modified for perspective jitter
        let new_z = proj.col(2);
        assert!(
            (new_z[0] - original_z[0]).abs() > 0.0001,
            "col2[0] should change"
        );
        assert!(
            (new_z[1] - original_z[1]).abs() > 0.0001,
            "col2[1] should change"
        );
    }
}
