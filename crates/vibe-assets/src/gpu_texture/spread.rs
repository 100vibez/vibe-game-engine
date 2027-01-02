//! Roughness that is widened by the spread of the normal map of the same surface (ADR-0098).
//!
//! A small size of a normal map holds one direction for many of the full size. The
//! highlight of one direction is narrower than that of the many, and it sparkles. So each
//! smaller size of the roughness texture gets the spread of the full directions that its
//! texel covers. The spread follows from the length `r` of their mean: `2 (1 - r) / r` is
//! added to the square of alpha (Toksvig 2005).

use super::{Level, MipChain, TextureContent};

/// Why a roughness texture cannot get the spread of a normal map.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mismatch {
    /// The normal map is smaller, or no size of it is that of the roughness texture.
    Size {
        /// Width and height of the normal map.
        normals: (u32, u32),
        /// Width and height of the roughness texture.
        roughness: (u32, u32),
    },
    /// One of the two holds something else.
    Content,
}

impl std::fmt::Display for Mismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Size { normals, roughness } => write!(
                f,
                "the normal map has {}x{} pixels, and no size of it is the {}x{} of the \
                 roughness texture",
                normals.0, normals.1, roughness.0, roughness.1
            ),
            Self::Content => write!(f, "the textures are not a normal map and a roughness"),
        }
    }
}

/// Adds the spread of `normals`, the full size of a normal map, to the roughness of each
/// smaller size of `roughness`. The full size of the roughness texture changes only when the
/// normal map is larger. Nothing changes when the sizes do not fit.
///
/// # Errors
///
/// Returns why nothing was changed.
pub fn widen(roughness: &mut MipChain, normals: &Level) -> Result<(), Mismatch> {
    let is_roughness = roughness.content == TextureContent::MetallicRoughness;
    let is_normal = normals.pixels.len() == (normals.width * normals.height * 2) as usize;
    if !is_roughness || !is_normal {
        return Err(Mismatch::Content);
    }
    let first = &roughness.levels[0];
    let larger = halvings((normals.width, normals.height), (first.width, first.height)).ok_or(
        Mismatch::Size {
            normals: (normals.width, normals.height),
            roughness: (first.width, first.height),
        },
    )?;
    let mut means = first_means(normals);
    for (index, level) in roughness.levels.iter_mut().enumerate() {
        // The size of the normal map whose texels are those of this level.
        let size = index + larger;
        if size == 0 {
            continue;
        }
        while means.size < size {
            means = means.halved();
        }
        widen_level(level, &means);
    }
    Ok(())
}

/// Adds the spread of the directions of a layer of ground, in red and green of its full size, to
/// the roughness in blue of each smaller size (REQ-RND-167).
pub(super) fn widen_ground(levels: &mut [Level]) {
    let [full, smaller @ ..] = levels else {
        return;
    };
    let directions = |index: usize| direction([full.pixels[index * 4], full.pixels[index * 4 + 1]]);
    let mut means = Means::of_blocks(full.width, full.height, directions, 1);
    for level in smaller {
        for (texel, mean) in level
            .pixels
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(&means.means)
        {
            texel[2] = widened(texel[2], *mean);
        }
        means = means.halved();
    }
}

/// How often the normal map is halved to get the size of the roughness texture.
fn halvings(mut normals: (u32, u32), roughness: (u32, u32)) -> Option<usize> {
    let mut count = 0;
    loop {
        if normals == roughness {
            return Some(count);
        }
        if normals == (1, 1) || normals.0 < roughness.0 || normals.1 < roughness.1 {
            return None;
        }
        normals = ((normals.0 / 2).max(1), (normals.1 / 2).max(1));
        count += 1;
    }
}

/// Adds the spread of each texel to its roughness.
fn widen_level(level: &mut Level, means: &Means) {
    let texels = level
        .pixels
        .as_chunks_mut::<2>()
        .0
        .iter_mut()
        .zip(&means.means);
    for (texel, mean) in texels {
        texel[0] = widened(texel[0], *mean);
    }
}

/// A stored roughness with the spread of directions that have this mean.
fn widened(roughness: u8, mean: [f32; 3]) -> u8 {
    let square = (f32::from(roughness) / 255.0).powi(4) + spread(mean);
    (square.min(1.0).powf(0.25) * 255.0).round() as u8
}

/// What directions with this mean add to the square of alpha: `(1 - r) / r` is their
/// variance along one direction (Toksvig 2005, formula 1), and the square of alpha is that
/// of both.
fn spread(mean: [f32; 3]) -> f32 {
    let length = mean.iter().map(|part| part * part).sum::<f32>().sqrt();
    // One direction has no spread, and its length is 1 but for the last bits of a float.
    if length > 1.0 - 1e-6 {
        return 0.0;
    }
    2.0 * (1.0 - length.max(1e-6)) / length.max(1e-6)
}

/// The mean of the full directions under each texel of one size of a normal map.
struct Means {
    /// Which size: 1 is the first smaller one.
    size: usize,
    width: u32,
    height: u32,
    means: Vec<[f32; 3]>,
}

/// The means of the first smaller size, from the stored directions of the full one.
fn first_means(normals: &Level) -> Means {
    let directions = |index: usize| {
        let pixel = &normals.pixels[index * 2..index * 2 + 2];
        direction([pixel[0], pixel[1]])
    };
    Means::of_blocks(normals.width, normals.height, directions, 1)
}

impl Means {
    /// The means of the next smaller size.
    fn halved(&self) -> Self {
        let means = |index: usize| self.means[index];
        Self::of_blocks(self.width, self.height, means, self.size + 1)
    }

    /// Averages blocks of 2x2 of a size, as `mipmaps.rs` does with pixels.
    fn of_blocks(width: u32, height: u32, value: impl Fn(usize) -> [f32; 3], size: usize) -> Self {
        let (half_width, half_height) = ((width / 2).max(1), (height / 2).max(1));
        let at = |x: u32, y: u32| value((y.min(height - 1) * width + x.min(width - 1)) as usize);
        let mut means = Vec::with_capacity((half_width * half_height) as usize);
        for y in 0..half_height {
            for x in 0..half_width {
                let four = [(0, 0), (1, 0), (0, 1), (1, 1)]
                    .map(|(right, below)| at(2 * x + right, 2 * y + below));
                means.push(mean_of(four));
            }
        }
        Self {
            size,
            width: half_width,
            height: half_height,
            means,
        }
    }
}

/// The mean of four vectors.
fn mean_of(four: [[f32; 3]; 4]) -> [f32; 3] {
    std::array::from_fn(|axis| four.iter().map(|part| part[axis]).sum::<f32>() / 4.0)
}

/// The direction of stored X and Y, as the shaders calculate it.
fn direction([x, y]: [u8; 2]) -> [f32; 3] {
    let [x, y] = [x, y].map(|value| f32::from(value) / 127.5 - 1.0);
    [x, y, (1.0 - x * x - y * y).max(0.0).sqrt()]
}

#[cfg(test)]
mod tests;
