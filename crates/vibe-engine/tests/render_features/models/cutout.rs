//! REQ-RND-154, criterion 8: a picture that cuts holes covers the same in the distance.
use super::{write_file, write_gltf};
use crate::common::*;
use serde_json::json;
use std::io::Cursor;
use vibe_engine::math::Vec3;
use vibe_engine::render::TextureCompression;
use vibe_engine::renderer::{AmbientLight, DirectionalLight, RenderConfig};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

/// The side of the picture, in texels.
const SIDE: u32 = 256;
/// The share of the texels of the picture that are drawn.
const COVERED: f32 = 0.25;

/// A white picture of which a quarter of the texels, spread without order, are opaque: the
/// tips of thin blades. Averaged over 16 texels, three places of a hundred reach a cutoff of
/// a half.
fn blades() -> Vec<u8> {
    let opaque = |x: u32, y: u32| {
        let mixed = (x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA6B)).wrapping_mul(31);
        (mixed >> 13) % 4 == 0
    };
    let picture = image::RgbaImage::from_fn(SIDE, SIDE, |x, y| {
        image::Rgba([255, 255, 255, if opaque(x, y) { 255 } else { 0 }])
    });
    let mut file = Cursor::new(Vec::new());
    let format = image::ImageFormat::Png;
    picture.write_to(&mut file, format).expect("encode image");
    file.into_inner()
}

/// The share of the pixels of the left square that are drawn, with the camera so far away
/// that a pixel covers `texels` texels of the picture across.
fn drawn_share(model: &str, texels: f32) -> Option<f32> {
    let mut scene = TestScene {
        doc: SceneDocument::new("blades"),
        eye: Vec3::Z * 5.0,
        target: Vec3::ZERO,
    };
    let height = texels * 2.0 * HEIGHT as f32 / SIDE as f32;
    let camera = scene.doc.spawn("Camera").position_vec(scene.eye);
    let camera = camera.looking_at(Vec3::ZERO);
    camera.camera_orthographic(height).build();
    scene.exposed(-1.2_f32.log2());
    scene.sun(DirectionalLight::new(Vec3::NEG_Z, Vec3::ONE).with_intensity(3.0));
    scene.doc.spawn("blades").mesh_asset(model).build();

    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.);
    let mut renderer = scene.renderer_with(&config, TextureCompression::Off)?;
    let none = AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.,
    };
    renderer.world_mut().insert_resource(none);
    let hdr = renderer.render_hdr(2).expect("HDR picture");
    // The left square is two units wide and ends at the middle of the picture.
    let per_unit = HEIGHT as f32 / height;
    let (right, middle) = (WIDTH / 2, HEIGHT / 2);
    let side = ((2.0 * per_unit) as u32 - 2).min(HEIGHT - 2).min(right - 2);
    let (mut drawn, mut all) = (0, 0);
    for y in middle - side / 2..middle + side / 2 {
        for x in right - 1 - side..right - 1 {
            drawn += u32::from(hdr.get_pixel(x, y).0[0] > 0.1);
            all += 1;
        }
    }
    Some(drawn as f32 / all as f32)
}

// REQ-RND-154, criterion 8
#[test]
fn req_rnd_154_thin_blades_are_drawn_in_the_distance() {
    let image = write_file("blades.png", &blades());
    let image = image.file_name().expect("a name").to_string_lossy();
    let blades = json!({
        "pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":1,
            "baseColorTexture":{"index":0}},
        "alphaMode":"MASK","alphaCutoff":0.5
    });
    let model = write_gltf(
        "blades",
        json!({"materials":[blades,blades],"textures":[{"source":0}],"images":[{"uri":image}]}),
    );
    // Near the camera a texel is a pixel, and a quarter of them are drawn.
    let near = require_gpu!(drawn_share(&model, 1.0));
    assert!((near - COVERED).abs() < 0.05, "near: {near}");
    // Far away a pixel shows the average of many texels, and still about a quarter are
    // drawn. Without the coverage kept at import it is three of a hundred and then none.
    for texels in [4.0, 8.0] {
        let far = require_gpu!(drawn_share(&model, texels));
        assert!(
            (0.15..0.4).contains(&far),
            "{texels} texels to a pixel: {far}"
        );
    }
}
