//! Halton jitter sequence generation for TAA.
//!
//! This module provides functions for generating sub-pixel jitter offsets using
//! the Halton sequence, which provides well-distributed samples for temporal
//! anti-aliasing.

use glam::Mat4;

/// How many places inside a pixel temporal smoothing samples, one in each frame, before they repeat.
/// `shaders/temporal.wgsl` has the same number.
pub const SAMPLE_PLACES: u32 = 16;

/// The place that temporal smoothing samples in a frame, from 0 to `SAMPLE_PLACES - 1`.
///
/// Each round of `SAMPLE_PLACES` frames has every place once, and another order than the round
/// before. A thing that the samples miss is therefore missed at the same places, but not at the same
/// times, and a light that blinks is dark at the same times, but not at the same places. That is
/// how smoothing tells the two apart (ADR-0186).
///
/// Two frames of a pair change places at random, and so do the pairs of a quarter. The quarters
/// change places with the ones beside them: in one round the two in the middle, in the next the
/// first two, the last two or both. So each quarter stays spread over the whole pixel, as in a
/// Halton sequence, and a light that blinks does not keep meeting the same places. A place comes
/// back after 5 to 27 frames.
#[must_use]
pub fn sample_place(frame: u32) -> u32 {
    let (round, step) = (frame / SAMPLE_PLACES, frame % SAMPLE_PLACES);
    let turns = scattered(round);
    let quarter = step / 4;
    let quarter = if round % 2 == 1 {
        [0, 2, 1, 3][quarter as usize]
    } else {
        // Bit 0 says whether the first two change places, and bit 1 whether the last two do.
        let turned = 1 + (turns >> 16) % 3;
        quarter ^ (turned >> (quarter / 2) & 1)
    };
    let pair = step / 2;
    let within = (step % 4) ^ (turns >> pair & 1) ^ (turns >> (8 + step / 4) & 1) << 1;
    // The Halton sequence starts at 1, so its quarters start one place earlier.
    (4 * quarter + within + SAMPLE_PLACES - 1) % SAMPLE_PLACES
}

/// Bits that look random, and are the same for the same number: PCG, as in `probe_trace.wgsl`.
fn scattered(number: u32) -> u32 {
    let state = number.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let word = ((state >> ((state >> 28) + 4)) ^ state).wrapping_mul(277_803_737);
    (word >> 22) ^ word
}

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
    fn each_round_has_every_place_once_in_another_order() {
        let round = |round: u32| -> Vec<u32> {
            let first = round * SAMPLE_PLACES;
            (first..first + SAMPLE_PLACES).map(sample_place).collect()
        };
        let mut same = 0;
        for i in 0..1000 {
            let mut places = round(i);
            same += u32::from(places == round(i + 1));
            places.sort_unstable();
            assert!(places.into_iter().eq(0..SAMPLE_PLACES), "round {i}");
        }
        assert!(
            same < 5,
            "{same} of 1000 rounds repeat the order before them"
        );
    }

    #[test]
    fn a_place_comes_back_after_about_a_round() {
        let mut last = [0; SAMPLE_PLACES as usize];
        for frame in 0..16_000 {
            let before = std::mem::replace(&mut last[sample_place(frame) as usize], frame);
            let gap = frame - before;
            assert!(
                frame < 16 || (5..=27).contains(&gap),
                "frame {frame}: {gap}"
            );
        }
    }

    /// For how many frames, at most, each place sees the same as the last time, if a light is on for
    /// the first half of each period.
    fn longest_alike(period: u32, start: u32) -> u32 {
        let mut was_lit = [false; SAMPLE_PLACES as usize];
        let (mut longest, mut alike) = (0, 0);
        for frame in 0..16_000 {
            let is_lit = (frame + start) % period < period / 2;
            let was_lit = &mut was_lit[sample_place(frame) as usize];
            alike = if is_lit == *was_lit { alike + 1 } else { 0 };
            longest = longest.max(alike);
            *was_lit = is_lit;
        }
        longest
    }

    /// Whatever the period, and wherever the light starts, some places that were in the dark in one
    /// round soon see the light.
    #[test]
    fn a_light_that_blinks_does_not_follow_the_places() {
        for period in [2, 4, 8, 16] {
            for start in 0..period {
                let longest = longest_alike(period, start);
                assert!(longest < 64, "{start}, {period} frames: {longest} alike");
            }
        }
    }

    #[test]
    fn any_two_frames_of_a_pair_sample_both_halves_of_a_pixel() {
        for pair in 0..4000 {
            let [first, second] = [0, 1]
                .map(|i| get_jitter_offset(sample_place(2 * pair + i), SAMPLE_PLACES)[0] < 0.0);
            assert_ne!(first, second, "pair {pair}");
        }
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
