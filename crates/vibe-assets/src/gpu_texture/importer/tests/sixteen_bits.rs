//! REQ-ASSET-031: a normal map from a file with 16 bits for each channel keeps them.

use super::*;
use crate::NormalBits;

/// The steepest slope of the ramp: that of the water of issue #1308.
const SLOPE: f32 = 0.0128;
const WIDTH: u32 = 256;
const HEIGHT: u32 = 8;

/// X of the direction of a surface whose slope goes evenly from `-SLOPE` to `SLOPE` over
/// the width of the picture.
fn exact(x: u32) -> f32 {
    let slope = SLOPE * (2.0 * x as f32 / (WIDTH - 1) as f32 - 1.0);
    -slope / (1.0 + slope * slope).sqrt()
}

/// The three parts of the direction at a pixel of the ramp. Y is a tenth of X.
fn direction(x: u32) -> [f32; 3] {
    let (x, y) = (exact(x), exact(x) / 10.0);
    [x, y, (1.0 - x * x - y * y).sqrt()]
}

fn encoded<P: image::PixelWithColorType>(
    picture: &image::ImageBuffer<P, Vec<P::Subpixel>>,
) -> Vec<u8>
where
    [P::Subpixel]: image::EncodableLayout,
{
    let mut bytes = std::io::Cursor::new(Vec::new());
    picture
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("a picture can be encoded");
    bytes.into_inner()
}

/// The ramp as a PNG file with 16 bits for each channel.
fn ramp_16() -> Vec<u8> {
    encoded(&image::ImageBuffer::from_fn(WIDTH, HEIGHT, |x, _| {
        image::Rgb(direction(x).map(|part| ((part + 1.0) * 32767.5).round() as u16))
    }))
}

/// The ramp as a PNG file with 8 bits for each channel.
fn ramp_8() -> Vec<u8> {
    encoded(&image::ImageBuffer::from_fn(WIDTH, HEIGHT, |x, _| {
        image::Rgb(direction(x).map(|part| ((part + 1.0) * 127.5).round() as u8))
    }))
}

fn eight_bits() -> PictureSettings {
    PictureSettings {
        normal_bits: NormalBits::Eight,
        ..Default::default()
    }
}

fn normal(importer: &TextureImporter, source: &[u8], settings: PictureSettings) -> GpuTexture {
    let contents = [TextureContent::Normal];
    let textures = importer.import_with("ramp", source, &contents, settings);
    textures.expect("a png").remove(0)
}

/// X and Y of the direction of each pixel of a level.
fn directions(texture: &GpuTexture, level: usize) -> Vec<[f32; 2]> {
    let bytes = &texture.levels[level];
    if texture.channel_bytes == 2 {
        let pixels = bytes.as_chunks::<4>().0.iter();
        let part = |low, high| f32::from(u16::from_le_bytes([low, high])) / 32767.5 - 1.0;
        return pixels
            .map(|&[a, b, c, d]| [part(a, b), part(c, d)])
            .collect();
    }
    let pixels = bytes.as_chunks::<2>().0.iter();
    pixels
        .map(|pixel| pixel.map(|part| f32::from(part) / 127.5 - 1.0))
        .collect()
}

/// How many different X the first row has, and how far the worst X is from the exact one.
fn steps_and_error(texture: &GpuTexture) -> (usize, f32) {
    let row = &directions(texture, 0)[..WIDTH as usize];
    let mut different: Vec<u32> = row.iter().map(|xy| xy[0].to_bits()).collect();
    different.sort_unstable();
    different.dedup();
    let errors = row.iter().zip(0..).map(|(xy, x)| (xy[0] - exact(x)).abs());
    (different.len(), errors.fold(0.0, f32::max))
}

// Criteria 1 and 4
#[test]
fn req_asset_031_a_gentle_slope_keeps_its_steps_from_a_file_with_16_bits() {
    let importer = TextureImporter::new(None, None);
    let fine = normal(&importer, &ramp_16(), PictureSettings::default());
    assert_eq!((fine.channel_bytes, fine.is_compressed), (2, false));
    assert_eq!(fine.levels[0].len(), (WIDTH * HEIGHT * 4) as usize);
    assert_eq!(fine.levels.len(), 9);
    assert_eq!(fine.bytes_per_row(0), WIDTH * 4);
    let (steps, error) = steps_and_error(&fine);
    // Every pixel of the row has its own direction, half a step of 16 bits from the exact one.
    assert_eq!(steps, WIDTH as usize);
    assert!(error <= 0.5 / 32767.5 + 1e-7, "{error}");

    // The setting of the picture, and a file with 8 bits, give the texture of before.
    for coarse in [
        normal(&importer, &ramp_16(), eight_bits()),
        normal(&importer, &ramp_8(), PictureSettings::default()),
    ] {
        assert_eq!((coarse.channel_bytes, coarse.is_compressed), (1, false));
        assert_eq!(coarse.levels[0].len(), (WIDTH * HEIGHT * 2) as usize);
        let (steps, error) = steps_and_error(&coarse);
        assert!(steps <= 5, "{steps}");
        assert!(error > 0.003, "{error}");
    }
    let from_8 = normal(&importer, &ramp_8(), eight_bits());
    assert_eq!(
        from_8,
        normal(&importer, &ramp_8(), PictureSettings::default())
    );
}

// Criterion 2
#[test]
fn req_asset_031_the_smaller_sizes_and_a_turned_green_keep_the_bits() {
    let importer = TextureImporter::new(None, None);
    let fine = normal(&importer, &ramp_16(), PictureSettings::default());
    let (full, half) = (directions(&fine, 0), directions(&fine, 1));
    assert_eq!(half.len(), (WIDTH / 2 * HEIGHT / 2) as usize);
    for x in 0..WIDTH as usize / 2 {
        let mean = f32::midpoint(full[2 * x][0], full[2 * x + 1][0]);
        assert!((half[x][0] - mean).abs() <= 1.0 / 32767.5, "pixel {x}");
    }
    let last = directions(&fine, 8);
    assert_eq!(last.len(), 1);
    assert!(last[0][0].abs() <= 1.0 / 32767.5, "{last:?}");

    let down = PictureSettings {
        normal_green: NormalGreen::Down,
        ..Default::default()
    };
    let turned = directions(&normal(&importer, &ramp_16(), down), 0);
    for (turned, up) in turned.iter().zip(&full) {
        assert_eq!(turned[0], up[0]);
        assert!((turned[1] + up[1]).abs() <= 1.0 / 32767.5);
    }

    let one_size = PictureSettings {
        generate_mips: false,
        ..Default::default()
    };
    let alone = normal(&importer, &ramp_16(), one_size);
    assert_eq!(alone.levels, [fine.levels[0].clone()]);
}

// Criterion 2: a file whose directions have no length of 1 gets it, as with 8 bits.
#[test]
fn req_asset_031_a_direction_of_another_length_is_made_one() {
    let long = image::ImageBuffer::from_pixel(4, 4, image::Rgb([40000u16, 32768, 65535]));
    let importer = TextureImporter::new(None, None);
    let texture = normal(&importer, &encoded(&long), PictureSettings::default());
    let [x, y] = directions(&texture, 0)[0];
    let stored: [f32; 3] = [40000.0, 32768.0, 65535.0].map(|part| part / 32767.5 - 1.0);
    let length = stored.iter().map(|part| part * part).sum::<f32>().sqrt();
    assert!(length > 1.02, "{length}");
    assert!((x - stored[0] / length).abs() <= 1.0 / 32767.5, "{x}");
    assert!((y - stored[1] / length).abs() <= 1.0 / 32767.5, "{y}");
}

// Criterion 3: only the directions of a surface keep 16 bits.
#[test]
fn req_asset_031_the_other_textures_of_a_picture_have_8_bits() {
    let importer = TextureImporter::new(None, None);
    let contents = [
        TextureContent::Color,
        TextureContent::MetallicRoughness,
        TextureContent::Occlusion,
        TextureContent::Normal,
    ];
    let textures = importer
        .import("ramp", &ramp_16(), &contents)
        .expect("a png");
    let bytes: Vec<usize> = textures
        .iter()
        .map(|texture| texture.channel_bytes)
        .collect();
    assert_eq!(bytes, [1, 1, 1, 2]);
    let from_8 = importer
        .import("ramp", &ramp_8(), &contents)
        .expect("a png");
    assert!(from_8.iter().all(|texture| texture.channel_bytes == 1));
}

// Criterion 5: the map is not given to the encoder, and is kept in a file of its own.
#[test]
fn req_asset_031_a_map_with_16_bits_is_not_compressed_and_is_kept_once() {
    let folder = tempfile::tempdir().expect("a folder");
    let encoder = Arc::new(Counting::default());
    let importer = TextureImporter::new(Some(encoder.clone()), Some(folder.path().to_path_buf()));
    let big = image::ImageBuffer::from_fn(256, 256, |x, _| {
        image::Rgb(direction(x).map(|part| ((part + 1.0) * 32767.5).round() as u16))
    });
    let source = encoded(&big);

    let fine = normal(&importer, &source, PictureSettings::default());
    assert_eq!((fine.channel_bytes, fine.is_compressed), (2, false));
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 0);
    assert_eq!(files(folder.path()), 1);
    assert_eq!(normal(&importer, &source, PictureSettings::default()), fine);
    assert_eq!(files(folder.path()), 1);

    // The second time it was read from the file, not made again: another map that is put
    // under that name is the one that comes.
    let kept = std::fs::read_dir(folder.path()).expect("the folder");
    let kept = kept.flatten().next().expect("one file").path();
    let mut other = fine.clone();
    other.levels[0][..4].copy_from_slice(&[1, 2, 3, 4]);
    let bytes = ktx2_file::write(&other).expect("a map of 16 bits is written");
    std::fs::write(&kept, bytes).expect("the file is replaced");
    assert_eq!(
        normal(&importer, &source, PictureSettings::default()),
        other
    );
    std::fs::write(&kept, ktx2_file::write(&fine).expect("written")).expect("put back");

    // With 8 bits it is another texture, which the encoder gets, in another file.
    let coarse = normal(&importer, &source, eight_bits());
    assert_eq!(coarse.channel_bytes, 1);
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 1);
    assert_eq!(files(folder.path()), 2);
    assert_eq!(normal(&importer, &source, PictureSettings::default()), fine);
}

// Criterion 1: a file of 16 bits in which every value is one of 8 bits gains nothing from 16.
#[test]
fn req_asset_031_a_file_of_16_bits_with_values_of_8_bits_is_a_map_of_8_bits() {
    let widened = |one_more: u16| {
        encoded(&image::ImageBuffer::from_fn(WIDTH, HEIGHT, |x, y| {
            let of_8 = direction(x).map(|part| ((part + 1.0) * 127.5).round() as u16 * 257);
            let extra = if (x, y) == (3, 2) { one_more } else { 0 };
            image::Rgb([of_8[0] + extra, of_8[1], of_8[2]])
        }))
    };
    let importer = TextureImporter::new(None, None);
    let from_16 = normal(&importer, &widened(0), PictureSettings::default());
    assert_eq!(from_16.channel_bytes, 1);
    let from_8 = normal(&importer, &ramp_8(), PictureSettings::default());
    assert_eq!(from_16, from_8);

    // One value that is no value of 8 bits, and the map keeps the 16 bits of its file.
    let fine = normal(&importer, &widened(1), PictureSettings::default());
    assert_eq!(fine.channel_bytes, 2);
}
