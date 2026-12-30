use std::sync::atomic::AtomicUsize;

use super::super::{compressed_bytes, EncodeError};
use super::*;
use crate::{TextureEdges, TextureFilter};

/// Counts how often it is used, and writes a number into all blocks.
#[derive(Default)]
struct Counting {
    version: u8,
    calls: AtomicUsize,
}

impl TextureEncoder for Counting {
    fn id(&self) -> String {
        format!("counting {}", self.version)
    }

    fn encode(&self, image: &MipChain) -> Result<Vec<Vec<u8>>, EncodeError> {
        self.calls.fetch_add(1, Ordering::Relaxed);
        let blocks = |level: &super::super::Level| {
            vec![self.version; compressed_bytes(image.content, level.width, level.height)]
        };
        Ok(image.levels.iter().map(blocks).collect())
    }
}

/// An encoder that never works.
struct Broken;

impl TextureEncoder for Broken {
    fn id(&self) -> String {
        "broken".to_string()
    }

    fn encode(&self, _: &MipChain) -> Result<Vec<Vec<u8>>, EncodeError> {
        Err(EncodeError("broken".to_string()))
    }
}

fn png(width: u32, height: u32, value: u8) -> Vec<u8> {
    let image = image::RgbaImage::from_pixel(width, height, image::Rgba([value, 50, 100, 255]));
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("a picture can be encoded");
    bytes.into_inner()
}

fn green_points(normal_green: NormalGreen) -> PictureSettings {
    PictureSettings {
        normal_green,
        ..Default::default()
    }
}

fn files(folder: &Path) -> usize {
    std::fs::read_dir(folder).map_or(0, Iterator::count)
}

// REQ-RND-025, criterion 9
#[test]
fn an_image_is_compressed_once() {
    let folder = tempfile::tempdir().expect("a folder");
    let encoder = Arc::new(Counting::default());
    let source = png(256, 256, 10);
    let contents = [TextureContent::Color, TextureContent::Occlusion];
    let import = || {
        let importer =
            TextureImporter::new(Some(encoder.clone()), Some(folder.path().to_path_buf()));
        importer.import("test", &source, &contents).expect("a png")
    };
    let first = import();
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 2);
    assert_eq!(import(), first);
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 2);
    assert_eq!(files(folder.path()), 2);
}

// REQ-RND-025, criterion 11
#[test]
fn a_changed_image_or_encoder_is_compressed_again() {
    let folder = tempfile::tempdir().expect("a folder");
    let import = |value, version| {
        let encoder = Arc::new(Counting {
            version,
            ..Default::default()
        });
        let importer =
            TextureImporter::new(Some(encoder.clone()), Some(folder.path().to_path_buf()));
        importer
            .import("test", &png(256, 256, value), &[TextureContent::Color])
            .expect("a png");
        encoder.calls.load(Ordering::Relaxed)
    };
    assert_eq!(import(10, 1), 1);
    assert_eq!(import(20, 1), 1, "another image");
    assert_eq!(import(10, 2), 1, "another encoder");
    assert_eq!(import(10, 1), 0, "the first one is still there");
}

// REQ-RND-025, criterion 6
#[test]
fn normals_that_would_be_far_away_stay_uncompressed_and_are_kept() {
    let folder = tempfile::tempdir().expect("a folder");
    // Blocks of zeros are directions that lie on the surface.
    let encoder = Arc::new(Counting::default());
    let importer = TextureImporter::new(Some(encoder.clone()), Some(folder.path().to_path_buf()));
    let source = png(256, 256, 128);
    let import = || importer.import("test", &source, &[TextureContent::Normal]);
    let first = import().expect("a png");
    assert!(!first[0].is_compressed);
    assert_eq!(first[0].levels[0].len(), 256 * 256 * 2);
    assert_eq!(import().expect("a png"), first);
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 1);
}

#[test]
fn a_damaged_file_is_made_again() {
    let folder = tempfile::tempdir().expect("a folder");
    let encoder = Arc::new(Counting::default());
    let importer = TextureImporter::new(Some(encoder), Some(folder.path().to_path_buf()));
    let source = png(256, 256, 10);
    let import = || importer.import("test", &source, &[TextureContent::Color]);
    let first = import().expect("a png");
    for entry in std::fs::read_dir(folder.path()).expect("the folder exists") {
        std::fs::write(entry.expect("a file").path(), b"nothing").expect("it can be written");
    }
    assert_eq!(import().expect("a png"), first);
}

// REQ-RND-025, criterion 12
#[test]
fn sizes_that_are_not_whole_blocks_stay_uncompressed() {
    let folder = tempfile::tempdir().expect("a folder");
    let encoder = Arc::new(Counting::default());
    let importer = TextureImporter::new(Some(encoder), Some(folder.path().to_path_buf()));
    let result = importer.import("test", &png(258, 256, 10), &[TextureContent::Normal]);
    let texture = result.expect("a png").remove(0);
    assert!(!texture.is_compressed);
    assert_eq!(texture.levels[0].len(), 258 * 256 * 2);
    assert_eq!(files(folder.path()), 0);
}

#[test]
fn without_a_working_encoder_the_pixels_are_used() {
    let broken: Arc<dyn TextureEncoder> = Arc::new(Broken);
    for encoder in [None, Some(broken)] {
        let importer = TextureImporter::new(encoder, None);
        let result = importer.import("test", &png(4, 4, 10), &[TextureContent::Occlusion]);
        let texture = result.expect("a png").remove(0);
        assert!(!texture.is_compressed);
        assert_eq!(texture.levels, [vec![10; 16], vec![10; 4], vec![10; 1]]);
    }
}

#[test]
fn small_images_are_not_kept() {
    let folder = tempfile::tempdir().expect("a folder");
    let encoder = Arc::new(Counting::default());
    let importer = TextureImporter::new(Some(encoder), Some(folder.path().to_path_buf()));
    let result = importer.import("test", &png(64, 64, 10), &[TextureContent::Color]);
    assert!(result.expect("a png")[0].is_compressed);
    assert_eq!(files(folder.path()), 0);
}

// REQ-RND-025, criteria 3 to 5 for a small picture. The real textures are measured by
// `vibe-reference textures`.
#[cfg(all(
    feature = "encoder-block-compression",
    feature = "encoder-texture-compressor"
))]
mod quality;
mod sixteen_bits;

// REQ-RND-038, criteria 2 and 5
#[test]
fn green_that_points_down_is_turned_around_in_normal_maps_only() {
    let encode = |green: u8| {
        let image = image::RgbaImage::from_pixel(256, 256, image::Rgba([128, green, 220, 255]));
        let mut bytes = std::io::Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, image::ImageFormat::Png)
            .expect("a picture can be encoded");
        bytes.into_inner()
    };
    let contents = [TextureContent::Normal, TextureContent::Color];
    let pixels = TextureImporter::new(None, None);
    let import = |green: u8, points: NormalGreen| {
        let textures = pixels.import_with("test", &encode(green), &contents, green_points(points));
        textures.expect("a png")
    };

    let down = import(90, NormalGreen::Down);

    assert_eq!(down[0], import(165, NormalGreen::Up)[0]);
    assert_eq!(down[1], import(90, NormalGreen::Up)[1]);
}

// REQ-RND-038, criterion 5
#[test]
fn a_normal_map_is_kept_once_for_each_way_that_green_points() {
    let folder = tempfile::tempdir().expect("a folder");
    let encoder = Arc::new(Counting::default());
    let importer = TextureImporter::new(Some(encoder.clone()), Some(folder.path().to_path_buf()));
    let source = png(256, 256, 10);
    let contents = [TextureContent::Normal, TextureContent::Color];
    let import = |points| {
        let textures = importer.import_with("test", &source, &contents, green_points(points));
        textures.expect("a png")
    };

    import(NormalGreen::Up);
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 2);
    // The colours are the ones that are kept.
    import(NormalGreen::Down);
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 3);
    import(NormalGreen::Down);
    import(NormalGreen::Up);
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 3);
    assert_eq!(files(folder.path()), 3);
}

/// Textures of a picture without smaller versions.
const ONE_SIZE: PictureSettings = PictureSettings {
    normal_green: NormalGreen::Up,
    filter: TextureFilter::Linear,
    edges: TextureEdges::Repeat,
    generate_mips: false,
    compression: PictureCompression::Blocks,
    normal_bits: NormalBits::File,
};

// REQ-RND-041, criterion 3
#[test]
fn req_rnd_041_a_texture_without_smaller_versions_has_one_level() {
    let image = image::RgbaImage::from_fn(8, 8, |x, y| image::Rgba([x as u8 * 30, 9, y as u8, 80]));
    let mut source = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut source, image::ImageFormat::Png)
        .expect("a picture can be encoded");
    let compressed: Arc<dyn TextureEncoder> = Arc::new(Counting::default());
    for encoder in [None, Some(compressed)] {
        let importer = TextureImporter::new(encoder, None);
        let import = |settings| {
            let contents = [TextureContent::Color, TextureContent::Occlusion];
            let textures = importer.import_with("test", source.get_ref(), &contents, settings);
            textures.expect("a png")
        };

        let one_size = import(ONE_SIZE);
        let all_sizes = import(PictureSettings::default());

        for (one, all) in one_size.iter().zip(&all_sizes) {
            assert_eq!((one.levels.len(), all.levels.len()), (1, 4));
            assert_eq!(one.levels[0], all.levels[0]);
            assert_eq!(one.is_compressed, all.is_compressed);
            // The light that the surface throws back does not depend on the setting.
            assert_eq!(one.average_color, all.average_color);
        }
    }
}

// REQ-RND-041, criterion 4
#[test]
fn req_rnd_041_a_texture_without_compression_has_the_pixels_of_the_picture() {
    let folder = tempfile::tempdir().expect("a folder");
    let encoder = Arc::new(Counting::default());
    let importer = TextureImporter::new(Some(encoder.clone()), Some(folder.path().to_path_buf()));
    let settings = PictureSettings {
        compression: PictureCompression::None,
        ..Default::default()
    };

    let textures = importer.import_with(
        "test",
        &png(256, 256, 77),
        &[TextureContent::Color],
        settings,
    );

    let texture = textures.expect("a png").remove(0);
    assert!(!texture.is_compressed);
    assert_eq!(texture.levels[0], [77, 50, 100, 255].repeat(256 * 256));
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 0);
    assert_eq!(files(folder.path()), 0, "only compressed textures are kept");
}

// REQ-RND-041, criterion 6
#[test]
fn req_rnd_041_textures_of_different_settings_are_kept_apart() {
    let folder = tempfile::tempdir().expect("a folder");
    let encoder = Arc::new(Counting::default());
    let importer = TextureImporter::new(Some(encoder.clone()), Some(folder.path().to_path_buf()));
    let source = png(256, 256, 10);
    let import = |settings| {
        let textures = importer.import_with("test", &source, &[TextureContent::Color], settings);
        textures.expect("a png").remove(0)
    };
    let uncompressed = PictureSettings {
        compression: PictureCompression::None,
        ..Default::default()
    };
    let sampled = PictureSettings {
        filter: TextureFilter::Nearest,
        edges: TextureEdges::Clamp,
        ..Default::default()
    };
    let first = [PictureSettings::default(), ONE_SIZE, uncompressed].map(import);
    assert_eq!(
        first.each_ref().map(|texture| texture.levels.len()),
        [9, 1, 9]
    );
    assert_eq!(
        first.each_ref().map(|texture| texture.is_compressed),
        [true, true, false]
    );

    // Each is found again, and none in the place of another.
    let again = [PictureSettings::default(), ONE_SIZE, uncompressed].map(import);
    assert_eq!(again, first);
    // How a texture is read changes nothing in it, so it is compressed once.
    assert_eq!(import(sampled), first[0]);
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 2);
    assert_eq!(files(folder.path()), 2);
}

/// A normal map whose texels lean to the left and to the right by turns.
fn bumpy_png(side: u32) -> Vec<u8> {
    let image = image::RgbaImage::from_fn(side, side, |x, _| {
        let x = if x % 2 == 0 { 80 } else { 175 };
        image::Rgba([x, 128, 240, 255])
    });
    let mut bytes = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("a picture can be encoded");
    bytes.into_inner()
}

// REQ-RND-057
#[test]
fn a_roughness_texture_gets_the_spread_of_its_normal_map_in_smaller_sizes() {
    let importer = TextureImporter::new(None, None);
    let source = png(16, 16, 0);
    let roughness = (source.as_slice(), PictureSettings::default());
    let plain = importer.import_roughness("test", roughness, &png(16, 16, 128));
    let widened = importer.import_roughness("test", roughness, &bumpy_png(16));
    let (plain, widened) = (plain.expect("a png"), widened.expect("a png"));
    // Green of the picture is the roughness, 50.
    assert_eq!(plain.levels[1][0], 50);
    assert_eq!(widened.levels[0], plain.levels[0]);
    assert!(widened.levels[1][0] > 100, "{}", widened.levels[1][0]);
}

// REQ-RND-057
#[test]
fn a_roughness_texture_is_kept_for_each_normal_map() {
    let folder = tempfile::tempdir().expect("a folder");
    let encoder = Arc::new(Counting::default());
    let importer = TextureImporter::new(Some(encoder.clone()), Some(folder.path().into()));
    let roughness = (png(256, 256, 0), PictureSettings::default());
    let import = |normals: &[u8]| {
        let roughness = (roughness.0.as_slice(), roughness.1);
        importer
            .import_roughness("test", roughness, normals)
            .expect("a png")
    };
    import(&bumpy_png(256));
    import(&bumpy_png(256));
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 1);
    import(&png(256, 256, 128));
    assert_eq!(encoder.calls.load(Ordering::Relaxed), 2);
    assert_eq!(files(folder.path()), 2);
}

// REQ-RND-057
#[test]
fn a_normal_map_of_another_size_leaves_the_roughness_as_it_is() {
    let importer = TextureImporter::new(None, None);
    let source = png(16, 16, 0);
    let roughness = (source.as_slice(), PictureSettings::default());
    let widened = importer.import_roughness("test", roughness, &bumpy_png(8));
    let plain = importer.import("test", &source, &[TextureContent::MetallicRoughness]);
    assert_eq!(widened.expect("a png"), plain.expect("a png")[0]);
}

// REQ-RND-163: blocks and the averages of smaller sizes would change numbers.
#[test]
fn numbers_are_kept_as_they_are_whatever_the_settings_say() {
    let encoder = Arc::new(Counting::default());
    let importer = TextureImporter::new(Some(encoder.clone()), None);
    let settings = PictureSettings {
        compression: PictureCompression::Blocks,
        generate_mips: true,
        ..Default::default()
    };
    let import = |content| {
        let textures = importer.import_with("map", &png(8, 8, 200), &[content], settings);
        textures.expect("a picture").remove(0)
    };
    assert!(import(TextureContent::Color).is_compressed);
    let calls = encoder.calls.load(Ordering::Relaxed);
    let map = import(TextureContent::Numbers);
    assert_eq!(encoder.calls.load(Ordering::Relaxed), calls);
    assert!(!map.is_compressed);
    assert_eq!(map.levels, [[200, 50, 100, 255].repeat(64)]);

    // Asked for together with a colour, it takes nothing from that one.
    let both = [TextureContent::Color, TextureContent::Numbers];
    let both = importer.import_with("map", &png(8, 8, 200), &both, settings);
    let both = both.expect("a picture");
    assert_eq!(both, [import(TextureContent::Color), map]);
}
