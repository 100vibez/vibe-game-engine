//! How much of a texture a mask keeps.

/// For each alpha from 0 to 255, the part of the pixels that have at least as much
/// (REQ-RND-156). `None` in place of it is a texture whose pixels are all solid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskShares(Box<[u16; 256]>);

impl MaskShares {
    /// Bytes in a file.
    const BYTES: usize = 512;

    /// The shares of pixels with 8-bit red, green, blue and alpha.
    #[must_use]
    pub fn of(rgba: &[u8]) -> Self {
        let pixels = rgba.as_chunks::<4>().0;
        let mut shares = Box::new([0_u16; 256]);
        let mut counts = [0_usize; 256];
        for pixel in pixels {
            counts[usize::from(pixel[3])] += 1;
        }
        let mut count = 0;
        for (share, of_alpha) in shares.iter_mut().zip(counts).rev() {
            count += of_alpha;
            let part = count as f64 / pixels.len().max(1) as f64;
            *share = (part * f64::from(u16::MAX)).round() as u16;
        }
        Self(shares)
    }

    /// The part of the pixels that a mask draws: those whose alpha, times that of the material, is
    /// not below the cutoff.
    #[must_use]
    pub fn drawn(&self, material_alpha: f32, cutoff: f32) -> f32 {
        let is_drawn = |alpha: &usize| *alpha as f32 / 255.0 * material_alpha >= cutoff;
        let first = (0..256).find(is_drawn);
        first.map_or(0.0, |alpha| f32::from(self.0[alpha]) / f32::from(u16::MAX))
    }

    /// The mean alpha, from 0 to 1.
    #[must_use]
    pub fn mean(&self) -> f32 {
        // Each step of alpha counts for the pixels that reach it.
        let steps: f32 = self.0[1..].iter().map(|share| f32::from(*share)).sum();
        steps / f32::from(u16::MAX) / 255.0
    }

    pub(super) fn to_bytes(&self) -> Vec<u8> {
        self.0
            .iter()
            .flat_map(|share| share.to_le_bytes())
            .collect()
    }

    pub(super) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let is_whole = bytes.len() == Self::BYTES;
        let shares = bytes.as_chunks::<2>().0.iter().copied();
        let shares: Vec<u16> = shares.map(u16::from_le_bytes).collect();
        let shares = is_whole.then_some(shares)?.try_into().ok()?;
        Some(Self(shares))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // REQ-RND-156, criterion 7
    #[test]
    fn req_rnd_156_a_mask_keeps_the_pixels_at_its_cutoff_and_above() {
        let of = |alphas: &[u8]| {
            let rgba: Vec<u8> = alphas.iter().flat_map(|alpha| [9, 9, 9, *alpha]).collect();
            MaskShares::of(&rgba)
        };
        assert_eq!(of(&[102; 4]).drawn(1.0, 0.5), 0.0);
        assert_eq!(of(&[153; 4]).drawn(1.0, 0.5), 1.0);
        // The alpha of the material counts as in the picture.
        assert_eq!(of(&[153; 4]).drawn(0.5, 0.5), 0.0);
        assert_eq!(of(&[255; 4]).drawn(0.5, 0.5), 1.0);
        let mixed = of(&[0, 100, 128, 255]);
        assert_eq!(mixed.drawn(1.0, 0.0), 1.0);
        assert!((mixed.drawn(1.0, 0.25) - 0.75).abs() < 1e-4);
        assert!((mixed.drawn(1.0, 0.5) - 0.5).abs() < 1e-4);
        assert!((mixed.drawn(1.0, 1.0) - 0.25).abs() < 1e-4);
        assert!((mixed.mean() - 483.0 / 4.0 / 255.0).abs() < 1e-4);
        assert_eq!(MaskShares::from_bytes(&mixed.to_bytes()), Some(mixed));
        assert_eq!(MaskShares::from_bytes(&[0; 100]), None);
    }
}
