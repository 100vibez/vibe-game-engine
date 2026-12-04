//! How far compressed normals are from the original ones.

use super::Level;

/// Average angle in degrees between the directions of a level and the ones that a GPU
/// reads from its BC5 blocks.
#[must_use]
pub fn normal_angle(level: &Level, blocks: &[u8]) -> f32 {
    let (width, height) = (level.width as usize, level.height as usize);
    let mut sum = 0.0_f64;
    for (index, block) in blocks.as_chunks::<16>().0.iter().enumerate() {
        let (left, top) = (index % width.div_ceil(4) * 4, index / width.div_ceil(4) * 4);
        let (x, y) = (bc4_values(&block[..8]), bc4_values(&block[8..]));
        for i in 0..16 {
            let (column, row) = (left + i % 4, top + i / 4);
            if column < width && row < height {
                let pixel = (row * width + column) * 2;
                let original = [level.pixels[pixel], level.pixels[pixel + 1]].map(f32::from);
                sum += f64::from(angle(direction(original), direction([x[i], y[i]])));
            }
        }
    }
    (sum / (width * height) as f64) as f32
}

/// The 16 values of a BC4 block, from 0 to 255. A GPU calculates them with more than 8
/// bits, so they are not rounded.
fn bc4_values(block: &[u8]) -> [f32; 16] {
    let (first, second) = (f32::from(block[0]), f32::from(block[1]));
    let mut palette = [first, second, 0.0, 0.0, 0.0, 0.0, 0.0, 255.0];
    let steps = if block[0] > block[1] { 7 } else { 5 };
    for i in 1..steps {
        palette[i + 1] = (first * (steps - i) as f32 + second * i as f32) / steps as f32;
    }
    let indices = block[2..8]
        .iter()
        .rev()
        .fold(0_u64, |bits, byte| bits << 8 | u64::from(*byte));
    std::array::from_fn(|i| palette[(indices >> (3 * i) & 7) as usize])
}

/// The direction that belongs to stored X and Y, as the shaders calculate it.
fn direction([x, y]: [f32; 2]) -> [f32; 3] {
    let (x, y) = (x / 127.5 - 1.0, y / 127.5 - 1.0);
    [x, y, (1.0 - x * x - y * y).max(0.0).sqrt()]
}

fn angle(a: [f32; 3], b: [f32; 3]) -> f32 {
    let length = |v: [f32; 3]| v.iter().map(|part| part * part).sum::<f32>().sqrt();
    let dot: f32 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    let cosine = dot / (length(a) * length(b)).max(1e-6);
    cosine.clamp(-1.0, 1.0).acos().to_degrees()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_has_the_values_between_its_two_ends() {
        // Pixel 0 uses the first end, pixel 1 the second one, pixel 2 the first step.
        let block = [255, 0, 0b1000_1000, 0, 0, 0, 0, 0];
        let values = bc4_values(&block);
        assert_eq!(values[..2], [255.0, 0.0]);
        assert!((values[2] - 255.0 * 6.0 / 7.0).abs() < 1e-3);
        // With the smaller end first, the last two values are 0 and 255.
        let block = [0, 255, 0b1111_0111, 0, 0, 0, 0, 0];
        assert_eq!(bc4_values(&block)[..2], [255.0, 0.0]);
    }

    // REQ-RND-025
    #[test]
    fn the_angle_of_compressed_normals_is_measured() {
        let level = Level {
            width: 4,
            height: 4,
            pixels: [128, 128].repeat(16),
        };
        let flat = |value: u8| [value, value, 0, 0, 0, 0, 0, 0].repeat(2);
        assert!(normal_angle(&level, &flat(128)) < 0.01);
        // X and Y of a direction that leans 45 degrees to a corner.
        let leaning = normal_angle(&level, &flat(191));
        assert!((leaning - 45.0).abs() < 1.0, "{leaning}");
    }
}
