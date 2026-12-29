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

/// How many texels of a size have an alpha at or above `cutoff`, and how many it has.
fn covered(level: &Level, cutoff: u8) -> (usize, usize) {
    let alphas = level.pixels.as_chunks::<4>().0.iter().map(|pixel| pixel[3]);
    let (mut covered, mut all) = (0, 0);
    for alpha in alphas {
        covered += usize::from(alpha >= cutoff);
        all += 1;
    }
    (covered, all)
}

/// Scales the alpha of every smaller size of a colour picture so that it covers what the
/// full size covers at `cutoff`, as nearly as its alphas allow. Colours are not changed. A
/// picture of another content, one that covers nothing and one that covers everything are
/// left as they are.
pub(super) fn keep_coverage(chain: &mut MipChain, cutoff: u8) {
    if chain.content != TextureContent::Color {
        return;
    }
    let Some((full, smaller)) = chain.levels.split_first_mut() else {
        return;
    };
    let wanted = covered(full, cutoff);
    if wanted.0 == 0 || wanted.0 == wanted.1 {
        return;
    }
    for level in smaller {
        let Some(edge) = edge_of_share(level, wanted, cutoff) else {
            continue;
        };
        for pixel in level.pixels.as_chunks_mut::<4>().0 {
            pixel[3] = scaled(pixel[3], edge, cutoff);
        }
    }
}

/// The alpha from which the texels of a size are drawn, so that their share is the nearest
/// that the size can have to that of the full size, of whose texels `wanted.0` of `wanted.1`
/// are drawn. The shares are compared as whole numbers, so two that are as near are found
/// to be as near.
///
/// Texels of one alpha are drawn or left out together, so a size has as many shares to choose
/// from as it has alphas, and one more: none drawn, which is an edge above its highest alpha
/// (up to 256). Of two shares that are as near, the larger is taken. So a size of one alpha
/// is drawn whole if the full size covers half or more, and not at all otherwise. A texel
/// without alpha is never drawn. `None` for a size that needs no change: nothing of it has
/// alpha, or nothing is to be drawn and nothing reaches the cutoff.
fn edge_of_share(level: &Level, wanted: (usize, usize), cutoff: u8) -> Option<u16> {
    let mut counts = [0_usize; 256];
    for pixel in level.pixels.as_chunks::<4>().0 {
        counts[usize::from(pixel[3])] += 1;
    }
    let texels: usize = counts.iter().sum();
    // How far a count of this size is from the share of the full size, times both sizes.
    let away = |drawn: usize| {
        let (here, full) = (drawn as u128 * wanted.1 as u128, wanted.0 as u128);
        here.abs_diff(full * texels as u128)
    };
    let highest = (1..=255_u8)
        .rev()
        .find(|alpha| counts[usize::from(*alpha)] > 0)?;
    // From none drawn, then from the most opaque texels downwards.
    let (mut edge, mut nearest, mut drawn) = (u16::from(highest) + 1, away(0), 0);
    for alpha in (1..=highest).rev() {
        let count = counts[usize::from(alpha)];
        if count == 0 {
            continue;
        }
        drawn += count;
        if away(drawn) > nearest {
            break;
        }
        (edge, nearest) = (u16::from(alpha), away(drawn));
    }
    let unchanged = edge > u16::from(highest) && highest < cutoff;
    (!unchanged).then_some(edge)
}

/// An alpha of a smaller size, scaled so that what was below `edge` is below `cutoff` and what
/// was at or above it is above, whatever the rounding. An opaque texel that is drawn stays
/// opaque.
///
/// What is drawn is lifted clear of the cutoff, to one and a half times the cutoff or as far
/// as an alpha goes. The filter of a texture mixes two sizes and the texels of one: with the
/// drawn texels just at the cutoff, every mix with a texel that is not drawn would fall below
/// it, and a thin shape would be lost between two sizes. Lifted, a place is drawn where one
/// of the two draws it and the other comes half way to its edge: an alpha half way to the
/// edge is put as far below the cutoff as what is drawn is above it. Up to a cutoff of two
/// thirds that is half of the cutoff, and all below the edge is scaled alike; above it the
/// lower half of the alphas takes more of the room.
fn scaled(alpha: u8, edge: u16, cutoff: u8) -> u8 {
    let (value, edge, cutoff) = (f32::from(alpha), f32::from(edge), f32::from(cutoff));
    let lifted = (cutoff * 1.5).floor().min(255.0);
    if value < edge {
        // Half way to the edge is as far below the cutoff as what is drawn is above it.
        let half = 2.0 * cutoff - lifted;
        let part = 2.0 * value / edge;
        let below = half * part.min(1.0) + (cutoff - half) * (part - 1.0).max(0.0);
        return below.floor().min(cutoff - 1.0) as u8;
    }
    if alpha == 255 {
        return 255;
    }
    let above = (value - edge) / (255.0 - edge).max(1.0);
    (lifted + above * (255.0 - lifted)).ceil().min(255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of thin blades: every fourth column is opaque, the others are holes.
    fn blades(size: u32) -> Vec<u8> {
        let texel = |x: u32| [40, 160, 60, if x.is_multiple_of(4) { 255 } else { 0 }];
        (0..size * size).flat_map(|i| texel(i % size)).collect()
    }

    /// The share of the texels of a size whose alpha is at or above `cutoff`.
    fn covered_share(level: &Level, cutoff: u8) -> f32 {
        let (covered, all) = covered(level, cutoff);
        covered as f32 / all.max(1) as f32
    }

    /// The shares that the sizes of a chain cover, from the full size down to one texel.
    fn shares(chain: &MipChain, cutoff: u8) -> Vec<f32> {
        let levels = chain.levels.iter();
        levels.map(|level| covered_share(level, cutoff)).collect()
    }

    /// A square picture of white texels with these alphas, and its chain with coverage kept.
    fn chains(side: u32, alpha: impl Fn(u32, u32) -> u8, cutoff: u8) -> (MipChain, MipChain) {
        let texel = |i: u32| [255, 255, 255, alpha(i % side, i / side)];
        let rgba: Vec<u8> = (0..side * side).flat_map(texel).collect();
        let plain = MipChain::new((side, side), &rgba, TextureContent::Color);
        let mut kept = plain.clone();
        keep_coverage(&mut kept, cutoff);
        (plain, kept)
    }

    // REQ-RND-154, criterion 8
    #[test]
    fn req_rnd_154_the_full_size_and_the_colours_of_a_cutout_are_not_changed() {
        let cutoff = cutoff_byte(0.5);
        let plain = MipChain::new((64, 64), &blades(64), TextureContent::Color);
        let mut kept = plain.clone();
        keep_coverage(&mut kept, cutoff);
        assert_eq!(kept.levels[0], plain.levels[0]);
        assert_ne!(kept.levels[1], plain.levels[1], "the next size is changed");
        let colours = |level: &Level| -> Vec<[u8; 3]> {
            let pixels = level.pixels.as_chunks::<4>().0.iter();
            pixels.map(|p| [p[0], p[1], p[2]]).collect()
        };
        for (level, before) in kept.levels.iter().zip(&plain.levels) {
            assert_eq!(colours(level), colours(before));
        }
    }

    // REQ-RND-154, criterion 8
    #[test]
    fn req_rnd_154_a_size_of_one_alpha_is_drawn_whole_or_not_at_all_down_to_one_texel() {
        let cutoff = cutoff_byte(0.5);
        // One column of four is opaque. Two columns average to a half or to nothing: a half
        // of the next size is drawn, which is as near to a quarter as nothing, and the larger
        // is taken. From four columns on every texel has an alpha of a quarter, and nothing is
        // nearer to a quarter than everything: nothing is drawn, down to the one texel.
        let (plain, kept) = chains(64, |x, _| if x.is_multiple_of(4) { 255 } else { 0 }, cutoff);
        assert_eq!(shares(&plain, cutoff), [0.25, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(shares(&kept, cutoff), [0.25, 0.5, 0.0, 0.0, 0.0, 0.0, 0.0]);
        // Three columns of four: averaged, everything is drawn from two columns on. The next
        // size could draw a half, which is as near to three quarters as everything, and the
        // larger is taken; below it everything is nearer to three quarters than nothing.
        let (plain, kept) = chains(64, |x, _| if x.is_multiple_of(4) { 0 } else { 255 }, cutoff);
        assert_eq!(shares(&plain, cutoff), [0.75, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
        assert_eq!(shares(&kept, cutoff), [0.75, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
    }

    // REQ-RND-154, criterion 8
    #[test]
    fn req_rnd_154_the_nearest_share_that_a_size_can_have_is_taken() {
        let cutoff = cutoff_byte(0.5);
        // Four squares with 4, 1, 1 and 0 opaque texels of 4: six of 16 are drawn. The next
        // size has the alphas 255, 64, 64 and 0, so it can draw one of four or three of four,
        // and one is nearer to a texel and a half. Larger texels make the same of the sizes
        // below.
        for scale in [1, 2, 4, 8] {
            let opaque = move |x: u32, y: u32| {
                let (x, y) = (x / scale, y / scale);
                let within = (x % 2, y % 2) == (0, 0);
                match (x / 2, y / 2) {
                    (0, 0) => true,
                    (1, 0) | (0, 1) => within,
                    _ => false,
                }
            };
            let alpha = move |x, y| if opaque(x, y) { 255 } else { 0 };
            let (plain, kept) = chains(4 * scale, alpha, cutoff);
            let size = scale.trailing_zeros() as usize + 1;
            assert_eq!(covered_share(&plain.levels[0], cutoff), 0.375);
            assert_eq!(covered_share(&plain.levels[size], cutoff), 0.25);
            let alphas = |chain: &MipChain| -> Vec<u8> {
                let pixels = chain.levels[size].pixels.as_chunks::<4>().0.iter();
                pixels.map(|p| p[3]).collect()
            };
            assert_eq!(alphas(&plain), [255, 64, 64, 0], "{scale}");
            assert_eq!(covered_share(&kept.levels[size], cutoff), 0.25, "{scale}");
            assert_eq!(
                alphas(&kept)[0],
                255,
                "{scale}: an opaque texel stays opaque"
            );
            // The one texel of the last size is not drawn: nothing is nearer than all.
            assert_eq!(shares(&kept, cutoff).last(), Some(&0.0));
        }
    }

    // REQ-RND-154, criterion 8
    #[test]
    fn req_rnd_154_of_two_shares_that_are_as_near_the_larger_is_drawn() {
        // 49 blocks of two by two texels; the upper two of the first 27 are opaque. The next
        // size has 27 texels of half an alpha, so it can draw 27 of 49 or none, and 54 of 196
        // is exactly between the two. As floating point numbers it is not.
        let alpha = |x: u32, y: u32| {
            let block = y / 2 * 7 + x / 2;
            if block < 27 && y.is_multiple_of(2) {
                255
            } else {
                0
            }
        };
        let (plain, kept) = chains(14, alpha, cutoff_byte(0.5));
        assert_eq!(shares(&plain, 128)[..2], [54.0 / 196.0, 27.0 / 49.0]);
        assert_eq!(shares(&kept, 128)[..2], [54.0 / 196.0, 27.0 / 49.0]);
        // The same with every texel four times as large, where the tie is two sizes down.
        let (_, kept) = chains(56, |x, y| alpha(x / 4, y / 4), cutoff_byte(0.5));
        assert_eq!(
            shares(&kept, 128)[..4],
            [54.0 / 196.0; 3]
                .into_iter()
                .chain([27.0 / 49.0])
                .collect::<Vec<_>>()[..]
        );
    }

    // REQ-RND-154, criterion 8
    #[test]
    fn req_rnd_154_a_half_opaque_card_stays_half_and_opaque_at_a_high_cutoff() {
        // The cutoff that a material with a colour factor of 0.6 in the alpha has for the
        // picture: 0.5 / 0.6. The opaque half must stay above it in every size.
        let cutoff = cutoff_byte(0.5 / 0.6);
        assert_eq!(cutoff, 213);
        let (_, kept) = chains(64, |x, _| if x < 32 { 255 } else { 0 }, cutoff);
        let both_halves = &kept.levels[..6];
        for level in both_halves {
            assert_eq!(covered_share(level, cutoff), 0.5, "{} wide", level.width);
            let pixels = level.pixels.as_chunks::<4>().0.iter();
            assert!(pixels.clone().all(|p| p[3] == 255 || p[3] == 0));
        }
    }

    // REQ-RND-154, criterion 8
    #[test]
    fn req_rnd_154_where_alphas_differ_a_smaller_size_covers_what_the_full_size_covers() {
        // A quarter of the texels, spread without order, are drawn, each with an alpha of
        // its own: the averages of a smaller size then differ, and none is drawn by a tie.
        let texel = |i: u32| {
            let mixed = i.wrapping_mul(0x9E37_79B1) ^ (i >> 7).wrapping_mul(0x85EB_CA6B);
            let alpha = 160 + (mixed >> 20) % 96;
            let drawn = (mixed >> 13).is_multiple_of(4);
            [255, 255, 255, if drawn { alpha as u8 } else { 0 }]
        };
        let rgba: Vec<u8> = (0..256 * 256).flat_map(texel).collect();
        let cutoff = cutoff_byte(0.5);
        let mut chain = MipChain::new((256, 256), &rgba, TextureContent::Color);
        let full = covered_share(&chain.levels[0], cutoff);
        assert!((full - 0.25).abs() < 0.01, "{full}");
        let averaged = covered_share(&chain.levels[2], cutoff);
        assert!(averaged < 0.05, "averaged, {averaged} is left");
        keep_coverage(&mut chain, cutoff);
        // A size of 16 texels has few alphas, each for many texels.
        for level in chain
            .levels
            .iter()
            .skip(1)
            .filter(|level| level.width >= 32)
        {
            let covered = covered_share(level, cutoff);
            assert!(
                (covered - full).abs() < 0.02,
                "{} wide covers {covered} for {full}",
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
        let cutoffs = [1, 2, 64, 128, 200, 255_u8];
        // An edge of 256 draws nothing.
        let pairs = (1..=256_u16).flat_map(|edge| cutoffs.map(|cutoff| (edge, cutoff)));
        for (edge, cutoff) in pairs {
            for alpha in 0..=255_u8 {
                let drawn = scaled(alpha, edge, cutoff) >= cutoff;
                let wanted = u16::from(alpha) >= edge;
                assert_eq!(drawn, wanted, "{alpha} at {edge} for {cutoff}");
            }
        }
    }

    // REQ-RND-154, criterion 8
    #[test]
    fn req_rnd_154_what_is_drawn_is_lifted_clear_of_the_cutoff() {
        // To one and a half times the cutoff, or as far as an alpha goes, and in order.
        assert_eq!(scaled(40, 40, 128), 192);
        assert_eq!(scaled(39, 40, 128), 124);
        assert_eq!(scaled(255, 40, 128), 255);
        assert_eq!(scaled(255, 255, 213), 255, "an opaque texel stays opaque");
        assert_eq!(scaled(254, 255, 213), 212);
        assert_eq!(scaled(200, 200, 230), 255);
        assert_eq!(scaled(9, 9, 20), 30);
        let lifted = (40..=255_u8).map(|alpha| scaled(alpha, 40, 128));
        assert!(lifted.is_sorted());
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
