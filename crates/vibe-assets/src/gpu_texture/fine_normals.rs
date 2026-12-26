//! Normal maps that keep the 16 bits of their file (REQ-ASSET-031).
//!
//! The directions are worked on as numbers with a point, and each size is made from the
//! exact one above it, not from its rounded pixels.

/// One size of a map: X and Y of the direction of each pixel, from -1 to 1.
struct Directions {
    width: u32,
    height: u32,
    xy: Vec<[f32; 2]>,
}

/// All sizes of a normal map, from pixels with 16-bit red, green, blue and alpha, or only the
/// full size. A pixel of the result is X and Y of its direction as two numbers of 16 bits,
/// each with its low byte first: 0 is -1, and 65,535 is 1.
///
/// `is_turned` says that green points down in the picture. In the result it points up.
pub(super) fn levels(
    (width, height): (u32, u32),
    rgba: &[u16],
    is_turned: bool,
    with_smaller: bool,
) -> Vec<Vec<u8>> {
    let green = if is_turned { -1.0 } else { 1.0 };
    let pixels = rgba.as_chunks::<4>().0.iter();
    let xy = pixels.map(|&[x, y, z, _]| {
        let [x, y] = stored_direction([x, y, z]);
        [x, y * green]
    });
    let mut size = Directions {
        width,
        height,
        xy: xy.collect(),
    };
    // Each size becomes bytes at once, so only one size is kept as numbers with a point.
    let mut levels = vec![to_bytes(&size)];
    let smaller = width.max(height).max(1).ilog2();
    for _ in 0..if with_smaller { smaller } else { 0 } {
        size = half_size(&size);
        levels.push(to_bytes(&size));
    }
    levels
}

/// X and Y of a direction that a file stores with all three parts.
///
/// Z is calculated from them later, which is only right for directions of length 1 that
/// point away from the surface. Some files have others.
fn stored_direction(stored: [u16; 3]) -> [f32; 2] {
    let [x, y, z] = stored.map(|value| f32::from(value) / 32767.5 - 1.0);
    let length = (x * x + y * y + z * z).sqrt();
    if z >= 0.0 && (length - 1.0).abs() < 0.02 {
        return [x, y];
    }
    of_length_one([x, y, z.max(0.0)])
}

/// X and Y of a direction of any length, at length 1.
fn of_length_one([x, y, z]: [f32; 3]) -> [f32; 2] {
    let length = (x * x + y * y + z * z).sqrt();
    // A direction without a length is one that points straight up.
    let scale = if length > 1e-6 { 1.0 / length } else { 0.0 };
    [x * scale, y * scale]
}

/// Averages the directions of blocks of 2x2 pixels.
fn half_size(source: &Directions) -> Directions {
    let (width, height) = ((source.width / 2).max(1), (source.height / 2).max(1));
    let at = |x: u32, y: u32| {
        let (x, y) = (x.min(source.width - 1), y.min(source.height - 1));
        let [x, y] = source.xy[(y * source.width + x) as usize];
        [x, y, (1.0 - x * x - y * y).max(0.0).sqrt()]
    };
    let mut xy = Vec::with_capacity(width as usize * height as usize);
    for y in 0..height {
        for x in 0..width {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| at(2 * x + dx, 2 * y + dy));
            let sum = [0, 1, 2].map(|part| four.iter().map(|direction| direction[part]).sum());
            xy.push(of_length_one(sum));
        }
    }
    Directions { width, height, xy }
}

/// The pixels of a size as the GPU keeps them.
fn to_bytes(size: &Directions) -> Vec<u8> {
    let parts = size.xy.iter().flatten();
    parts
        .flat_map(|part| (((part + 1.0) * 32767.5).round() as u16).to_le_bytes())
        .collect()
}
