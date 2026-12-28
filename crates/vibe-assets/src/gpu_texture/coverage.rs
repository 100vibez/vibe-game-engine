//! Smaller sizes of a cutout picture that cover as much as its full size (REQ-RND-154).
//!
//! A material with a cutoff draws a texel whose alpha is at or above the cutoff. The smaller
//! sizes of a picture are averages, also in the alpha: a leaf tip two texels wide has an
//! alpha of a half in the next size and less in the one after, so the tips of a plant vanish
//! in the distance, and the plant gets thinner than it is near the camera. Here the alpha of
//! each smaller size is scaled so that the share of its texels at or above the cutoff is that
//! of the full size.

use super::mipmaps::{Level, MipChain};
use super::TextureContent;

/// The alpha of a byte at which a material with `cutoff` draws a texel: the smallest byte
/// that is not below the cutoff.
#[must_use]
pub fn cutoff_byte(cutoff: f32) -> u8 {
    (cutoff * 255.0).ceil().clamp(1.0, 255.0) as u8
}

/// The share of the texels of a size whose alpha is at or above `cutoff`.
#[must_use]
pub fn covered_share(level: &Level, cutoff: u8) -> f32 {
    let alphas = level.pixels.as_chunks::<4>().0.iter().map(|pixel| pixel[3]);
    let (mut covered, mut all) = (0_usize, 0_usize);
    for alpha in alphas {
        covered += usize::from(alpha >= cutoff);
        all += 1;
    }
    covered as f32 / all.max(1) as f32
}

/// Scales the alpha of every smaller size of a colour picture so that it covers what the
/// full size covers at `cutoff`. Colours are not changed. A picture of another content, one
/// that covers nothing and one that covers everything are left as they are.
pub(super) fn keep_coverage(chain: &mut MipChain, cutoff: u8) {
    if chain.content != TextureContent::Color {
        return;
    }
    let Some((full, smaller)) = chain.levels.split_first_mut() else {
        return;
    };
    let wanted = covered_share(full, cutoff);
    if wanted <= 0.0 || wanted >= 1.0 {
        return;
    }
    for level in smaller {
        let Some(edge) = alpha_of_share(level, wanted) else {
            continue;
        };
        for pixel in level.pixels.as_chunks_mut::<4>().0 {
            pixel[3] = scaled(pixel[3], edge, cutoff);
        }
    }
}

/// The alpha that the share `wanted` of the texels of a size reaches, counted from the most
/// opaque one: the texels at or above it are the ones to draw. `None` for a size so small
/// that the share is less than half a texel, which stays as it is, and never 0, since no
/// scale draws a texel without alpha.
fn alpha_of_share(level: &Level, wanted: f32) -> Option<u8> {
    let mut counts = [0_usize; 256];
    for pixel in level.pixels.as_chunks::<4>().0 {
        counts[usize::from(pixel[3])] += 1;
    }
    let texels: usize = counts.iter().sum();
    let wanted = (wanted * texels as f32).round() as usize;
    if wanted == 0 {
        return None;
    }
    let mut reached = 0;
    for alpha in (1..=255_u8).rev() {
        reached += counts[usize::from(alpha)];
        if reached >= wanted {
            return Some(alpha);
        }
    }
    Some(1)
}

/// An alpha scaled so that `edge` becomes `cutoff`. What was at or above the edge stays at
/// or above the cutoff, and what was below stays below, whatever the rounding.
fn scaled(alpha: u8, edge: u8, cutoff: u8) -> u8 {
    let exact = f32::from(alpha) * f32::from(cutoff) / f32::from(edge);
    if alpha >= edge {
        exact.ceil().clamp(f32::from(cutoff), 255.0) as u8
    } else {
        exact.floor().min(f32::from(cutoff) - 1.0) as u8
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of thin blades: every fourth column is opaque, the others are holes.
    fn blades(size: u32) -> Vec<u8> {
        let texel = |x: u32| [40, 160, 60, if x % 4 == 0 { 255 } else { 0 }];
        (0..size * size).flat_map(|i| texel(i % size)).collect()
    }

    // REQ-RND-154, criterion 8
    #[test]
    fn req_rnd_154_smaller_sizes_of_a_cutout_cover_what_the_full_size_covers() {
        let cutoff = cutoff_byte(0.5);
        let plain = MipChain::new((64, 64), &blades(64), TextureContent::Color);
        // Averaged, a blade has an alpha of a half and then of a quarter: it is gone.
        assert_eq!(covered_share(&plain.levels[0], cutoff), 0.25);
        assert_eq!(covered_share(&plain.levels[2], cutoff), 0.0);

        let mut kept = plain.clone();
        keep_coverage(&mut kept, cutoff);
        assert_eq!(
            kept.levels[0], plain.levels[0],
            "the full size is not changed"
        );
        for (level, before) in kept.levels.iter().zip(&plain.levels).skip(1) {
            let colours = |level: &Level| -> Vec<[u8; 3]> {
                let pixels = level.pixels.as_chunks::<4>().0.iter();
                pixels.map(|p| [p[0], p[1], p[2]]).collect()
            };
            assert_eq!(colours(level), colours(before), "colours are not changed");
            if level.width < 4 {
                continue;
            }
            let covered = covered_share(level, cutoff);
            let step = 1.0 / (level.width * level.height) as f32;
            // Texels of one alpha are drawn together, so a size can cover more than asked.
            assert!(
                covered >= 0.25 - step,
                "{} wide covers {covered}",
                level.width
            );
        }
    }

    // REQ-RND-154, criterion 8
    #[test]
    fn req_rnd_154_coverage_is_kept_downwards_too() {
        // Pin holes in a sheet of uneven alpha: averaging closes them, and the sheet would
        // cover more in the distance than it does near the camera.
        let texel = |i: u32| {
            let (x, y) = (i % 32, i / 32);
            let hole = x % 4 == 0 && y % 4 == 0;
            let alpha = 200 + (x * 7 + y * 13) % 56;
            [200, 200, 200, if hole { 0 } else { alpha as u8 }]
        };
        let rgba: Vec<u8> = (0..32 * 32).flat_map(texel).collect();
        let cutoff = cutoff_byte(0.5);
        let mut chain = MipChain::new((32, 32), &rgba, TextureContent::Color);
        let full = covered_share(&chain.levels[0], cutoff);
        assert_eq!(full, 0.9375);
        assert_eq!(
            covered_share(&chain.levels[1], cutoff),
            1.0,
            "without the change"
        );
        keep_coverage(&mut chain, cutoff);
        let half = covered_share(&chain.levels[1], cutoff);
        assert!((half - full).abs() < 0.02, "{half} for {full}");
    }

    #[test]
    fn a_scaled_alpha_stays_on_its_side_of_the_cutoff() {
        for edge in 1..=255_u8 {
            for cutoff in [1, 2, 64, 128, 200, 255_u8] {
                for alpha in 0..=255_u8 {
                    let drawn = scaled(alpha, edge, cutoff) >= cutoff;
                    assert_eq!(drawn, alpha >= edge, "{alpha} at {edge} for {cutoff}");
                }
            }
        }
    }

    #[test]
    fn solid_and_empty_pictures_and_other_contents_are_left_alone() {
        let cutoff = cutoff_byte(0.5);
        for alpha in [0, 255] {
            let rgba: Vec<u8> = (0..64).flat_map(|_| [9, 9, 9, alpha]).collect();
            let plain = MipChain::new((8, 8), &rgba, TextureContent::Color);
            let mut kept = plain.clone();
            keep_coverage(&mut kept, cutoff);
            assert_eq!(kept.levels, plain.levels);
        }
        let plain = MipChain::new((8, 8), &blades(8), TextureContent::PremultipliedColor);
        let mut kept = plain.clone();
        keep_coverage(&mut kept, cutoff);
        assert_eq!(kept.levels, plain.levels);
    }
}
