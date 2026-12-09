//! BC4 blocks, the format of one channel, and BC5, which is two of them.
//!
//! The `block_compression` library takes the smallest and the largest value of a block as
//! its two ends. This encoder starts there, and then moves the ends to where the values
//! of the block are closest to the values in between, by least squares. It also tries the
//! form with 0 and 255 among the values, which fits blocks that reach one of them.

/// Each of the two ends is moved by up to this much, after least squares.
const SEARCH: i32 = 1;

/// Compresses one channel of 16 pixels, row by row, into a BC4 block.
#[must_use]
pub fn encode_block(values: &[u8; 16]) -> [u8; 8] {
    let (min, max) = values
        .iter()
        .fold((255, 0), |(min, max), &v| (v.min(min), v.max(max)));
    let mut best = Candidate::of(values, max, min);
    if best.error > 0.0 {
        best = best.min(refined(values, max, min));
    }
    if best.error > 0.0 && (min == 0 || max == 255) {
        let inner = values.iter().filter(|&&v| v != 0 && v != 255);
        let (low, high) = inner.fold((255, 0), |(min, max), &v| (v.min(min), v.max(max)));
        if low <= high {
            best = best.min(Candidate::of(values, low, high));
            best = best.min(refined(values, low, high));
        }
    }
    best.block()
}

/// The ends that least squares gives for a start, with a few around them.
fn refined(values: &[u8; 16], first: u8, second: u8) -> Candidate {
    let (first, second) = least_squares(values, first, second);
    let mut best = Candidate::of(values, first, second);
    let moved = |end: u8, by: i32| (i32::from(end) + by).clamp(0, 255) as u8;
    let steps = -SEARCH..=SEARCH;
    let pairs = steps
        .clone()
        .flat_map(|a| steps.clone().map(move |b| (a, b)));
    for (a, b) in pairs.map(|(a, b)| (moved(first, a), moved(second, b))) {
        // The order of the ends chooses the form, which has to stay the same.
        if (a > b) == (first > second) {
            best = best.min(Candidate::of(values, a, b));
        }
    }
    best
}

/// The values that a GPU reads for two ends. With the first end above the second, there
/// are six values in between. Otherwise four, and 0 and 255.
fn palette(first: u8, second: u8) -> [f32; 8] {
    let (a, b) = (f32::from(first), f32::from(second));
    let mut palette = [a, b, 0.0, 0.0, 0.0, 0.0, 0.0, 255.0];
    let steps = if first > second { 7 } else { 5 };
    for i in 1..steps {
        palette[i + 1] = (a * (steps - i) as f32 + b * i as f32) / steps as f32;
    }
    palette
}

/// Weight of the first end in each value of the palette, and whether the value depends
/// on the ends at all.
fn weight(index: usize, first_is_larger: bool) -> Option<f32> {
    let steps = if first_is_larger { 7.0 } else { 5.0 };
    match index {
        0 => Some(1.0),
        1 => Some(0.0),
        6 | 7 if !first_is_larger => None,
        _ => Some((steps - (index - 1) as f32) / steps),
    }
}

/// The ends that fit the values best, for the palette indices of the given ends.
fn least_squares(values: &[u8; 16], first: u8, second: u8) -> (u8, u8) {
    let candidate = Candidate::of(values, first, second);
    let larger = first > second;
    let (mut aa, mut ab, mut bb, mut ax, mut bx) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (i, &value) in values.iter().enumerate() {
        let Some(w) = weight(candidate.indices[i], larger) else {
            continue;
        };
        let (u, v, x) = (w, 1.0 - w, f32::from(value));
        aa += u * u;
        ab += u * v;
        bb += v * v;
        ax += u * x;
        bx += v * x;
    }
    let determinant = aa * bb - ab * ab;
    if determinant.abs() < 1e-6 {
        return (first, second);
    }
    let end = |value: f32| value.round().clamp(0.0, 255.0) as u8;
    let (a, b) = (
        end((ax * bb - bx * ab) / determinant),
        end((bx * aa - ax * ab) / determinant),
    );
    // Least squares can swap the ends, which would change the form.
    if (a > b) == larger && a != b {
        (a, b)
    } else {
        (first, second)
    }
}

/// Two ends, the nearest value of the palette for each pixel, and the squared error.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    ends: (u8, u8),
    indices: [usize; 16],
    error: f32,
}

impl Candidate {
    fn of(values: &[u8; 16], first: u8, second: u8) -> Self {
        let palette = palette(first, second);
        let mut indices = [0; 16];
        let mut error = 0.0;
        for (i, &value) in values.iter().enumerate() {
            let value = f32::from(value);
            let (index, distance) = palette
                .iter()
                .map(|entry| (entry - value).powi(2))
                .enumerate()
                .fold(
                    (0, f32::MAX),
                    |best, (j, d)| if d < best.1 { (j, d) } else { best },
                );
            indices[i] = index;
            error += distance;
        }
        Self {
            ends: (first, second),
            indices,
            error,
        }
    }

    fn min(self, other: Self) -> Self {
        if other.error < self.error {
            other
        } else {
            self
        }
    }

    fn block(&self) -> [u8; 8] {
        let bits = (0..16).fold(0_u64, |bits, i| bits | (self.indices[i] as u64) << (3 * i));
        let mut block = [0; 8];
        block[0] = self.ends.0;
        block[1] = self.ends.1;
        block[2..].copy_from_slice(&bits.to_le_bytes()[..6]);
        block
    }
}

/// Compresses the first `channels` channels of a level with pixels of 4 bytes into BC4
/// (one channel) or BC5 (two) blocks. The sides are multiples of 4.
#[must_use]
pub fn encode_level(pixels: &[u8], width: u32, height: u32, channels: usize) -> Vec<u8> {
    let (width, height) = (width as usize, height as usize);
    let (columns, rows) = (width / 4, height / 4);
    let mut blocks = Vec::with_capacity(columns * rows * 8 * channels);
    for index in 0..columns * rows * channels {
        let (block, channel) = (index / channels, index % channels);
        let (left, top) = (block % columns * 4, block / columns * 4);
        let values = std::array::from_fn(|i| {
            let (x, y) = (left + i % 4, top + i / 4);
            pixels[(y * width + x) * 4 + channel]
        });
        blocks.extend(encode_block(&values));
    }
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The values that the decoder of the library reads from a block.
    fn decoded(block: [u8; 8]) -> [u8; 16] {
        let mut rgba = [0; 64];
        block_compression::decode::decompress_blocks_as_rgba8(
            block_compression::CompressionVariant::BC4,
            4,
            4,
            &block,
            &mut rgba,
        );
        std::array::from_fn(|i| rgba[i * 4])
    }

    fn squared_error(values: &[u8; 16], block: [u8; 8]) -> u32 {
        let found = decoded(block);
        let pairs = values.iter().zip(found);
        pairs.map(|(&v, f)| u32::from(v.abs_diff(f)).pow(2)).sum()
    }

    #[test]
    fn a_block_of_one_value_is_exact() {
        for value in [0, 1, 128, 254, 255] {
            assert_eq!(decoded(encode_block(&[value; 16])), [value; 16]);
        }
    }

    #[test]
    fn two_values_are_exact() {
        let values = std::array::from_fn(|i| if i % 3 == 0 { 40 } else { 200 });
        assert_eq!(decoded(encode_block(&values)), values);
    }

    #[test]
    fn values_with_0_and_255_use_the_form_that_has_them() {
        let mut values = [100; 16];
        values[0] = 0;
        values[1] = 255;
        values[2] = 120;
        assert_eq!(squared_error(&values, encode_block(&values)), 0);
    }

    #[test]
    fn it_is_closer_than_the_smallest_and_largest_value_as_ends() {
        // Most values near the bottom, and one far away: the ends of the range leave the
        // many values between two steps.
        let values = [
            10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 90,
        ];
        let mut plain = [0; 8];
        plain[0] = 90;
        plain[1] = 10;
        let range = Candidate::of(&values, 90, 10);
        plain[2..].copy_from_slice(&range.block()[2..]);
        let ours = squared_error(&values, encode_block(&values));
        assert!(ours < squared_error(&values, plain), "{ours}");
    }

    #[test]
    fn a_level_has_the_blocks_of_both_channels_row_by_row() {
        // 8x4 pixels: red is 10 on the left and 20 on the right, green is 30 and 40.
        let pixels: Vec<u8> = (0..32)
            .flat_map(|i| {
                if i % 8 < 4 {
                    [10, 30, 0, 255]
                } else {
                    [20, 40, 0, 255]
                }
            })
            .collect();
        let blocks = encode_level(&pixels, 8, 4, 2);
        assert_eq!(blocks.len(), 32);
        let firsts: Vec<u8> = blocks
            .chunks(8)
            .map(|block| decoded(block.try_into().expect("8 bytes"))[0])
            .collect();
        assert_eq!(firsts, [10, 30, 20, 40]);
    }
}
