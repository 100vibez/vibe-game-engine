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

/// The blades of the picture: each is one texel wide and leans a little.
const BLADES: u32 = 74;

/// A white picture of thin blades, spread without order, that cover a quarter of it. A
/// blade is one texel wide: averaged over 16 texels, few places reach a cutoff of a half.
fn blades() -> Vec<u8> {
    blades_of(SIDE)
}

/// The picture of blades with `side` texels a side, and as many more blades.
fn blades_of(side: u32) -> Vec<u8> {
    let mixed = |blade: u32, salt: u32| (blade + 1).wrapping_mul(salt).rotate_left(13) % 4096;
    let mut picture = image::RgbaImage::from_pixel(side, side, image::Rgba([255, 255, 255, 0]));
    for blade in 0..BLADES * side / SIDE {
        let foot = mixed(blade, 0x9E37_79B1) as f32 / 4096.0 * side as f32;
        let lean = mixed(blade, 0x85EB_CA6B) as f32 / 4096.0 * 0.6 - 0.3;
        for y in 0..side {
            let x = (foot + lean * y as f32).rem_euclid(side as f32) as u32;
            picture.put_pixel(x.min(side - 1), y, image::Rgba([255; 4]));
        }
    }
    png(&picture)
}

/// A white picture whose left half is opaque and whose right half is a hole.
fn half() -> Vec<u8> {
    png(&image::RgbaImage::from_fn(SIDE, SIDE, |x, _| {
        image::Rgba([255, 255, 255, if x < SIDE / 2 { 255 } else { 0 }])
    }))
}

fn png(picture: &image::RgbaImage) -> Vec<u8> {
    let mut file = Cursor::new(Vec::new());
    let format = image::ImageFormat::Png;
    picture.write_to(&mut file, format).expect("encode image");
    file.into_inner()
}

/// A model of two squares that this picture cuts at a half, with `alpha` as the alpha of the
/// colour factor, which the shaders multiply the picture by.
fn cut_model(name: &str, picture: &[u8], alpha: f32) -> String {
    let image = write_file(&format!("{name}.png"), picture);
    let image = image.file_name().expect("a name").to_string_lossy();
    let cut = json!({
        "pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":1,
            "baseColorFactor":[1,1,1,alpha],"baseColorTexture":{"index":0}},
        "alphaMode":"MASK","alphaCutoff":0.5
    });
    write_gltf(
        name,
        json!({"materials":[cut,cut],"textures":[{"source":0}],"images":[{"uri":image}]}),
    )
}

/// The share of the pixels of the left square that are drawn, with the camera so far away
/// that a pixel covers `texels` texels of the picture across.
fn drawn_share(model: &str, texels: f32, compression: TextureCompression) -> Option<f32> {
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
    let mut renderer = scene.renderer_with(&config, compression)?;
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
    let model = cut_model("blades", &blades(), 1.0);
    // With the textures as they are, and compressed as a game has them.
    let kinds = [
        ("plain", TextureCompression::Off),
        ("compressed", TextureCompression::default()),
    ];
    for (kind, compression) in kinds {
        // Near the camera a texel is a pixel, and a quarter of them are drawn.
        let near = require_gpu!(drawn_share(&model, 1.0, compression.clone()));
        assert!((near - COVERED).abs() < 0.05, "{kind}, near: {near}");
        // Far away a pixel shows the average of many texels, at one size of the texture and
        // between two, and still about a quarter are drawn. Without the coverage kept at
        // import it is one of twenty at three texels, one of a hundred at six and then none.
        for texels in [3.0, 4.0, 6.0, 8.0, 16.0] {
            let far = require_gpu!(drawn_share(&model, texels, compression.clone()));
            let what = format!("{kind}, {texels} texels to a pixel: {far}");
            assert!((0.15..0.4).contains(&far), "{what}");
        }
    }
}

// REQ-RND-154, criterion 8
#[test]
fn req_rnd_154_a_colour_factor_takes_nothing_away_in_the_distance() {
    // With a colour factor of 0.6 in the alpha, a texel is drawn from an alpha of five
    // sixths on. Smaller sizes made for the cutoff of a half alone would lift what they draw
    // to three quarters, which is below that: the card would be gone in the distance.
    let cards = [
        (
            "blades",
            cut_model("blades_factor", &blades(), 0.6),
            0.15..0.4,
        ),
        ("half", cut_model("half_factor", &half(), 0.6), 0.45..0.55),
    ];
    for (name, model, wanted) in cards {
        for texels in [1.0, 3.0, 4.0, 8.0, 16.0] {
            let drawn = require_gpu!(drawn_share(&model, texels, TextureCompression::Off));
            let what = format!("{name}, {texels} texels to a pixel: {drawn}");
            assert!(wanted.contains(&drawn), "{what}");
        }
    }
}

/// How much of the sunlight reaches a white wall in the shadow of the left square, as a share
/// of the sunlight beside the shadow. The sun comes from the front and the right, so the
/// shadow lies on the wall to the left of the square, where the camera sees it. `shown` is
/// the height of what the camera shows, in metres: the shadow map of the sun is laid over
/// what the camera shows, so the more that is, the larger are its texels.
fn light_in_shadow(model: &str, shown: f32) -> Option<f32> {
    let centre = Vec3::new(-2.0, 0.0, 0.0);
    let mut scene = TestScene {
        doc: SceneDocument::new("shadow of a cutout"),
        eye: centre + Vec3::Z * 6.0,
        target: centre,
    };
    let camera = scene.doc.spawn("Camera").position_vec(scene.eye);
    let camera = camera.looking_at(centre);
    camera.camera_orthographic(shown).build();
    scene.exposed(-1.2_f32.log2());
    let towards = Vec3::new(-1.0, 0.0, -1.0).normalize();
    let sun = DirectionalLight::new(towards, Vec3::ONE).with_intensity(3.0);
    scene.sun(sun.with_shadows(true));
    scene.doc.spawn("squares").mesh_asset(model).build();
    // The face of the wall is two units behind the squares.
    let wall = Vec3::new(-2.0, 0.0, -2.1);
    scene.cube(wall, Vec3::new(12.0, 8.0, 0.2), matte(1.0, 1.0, 1.0));

    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.);
    cast_shadows(&mut config);
    let mut renderer = scene.renderer_with(&config, TextureCompression::Off)?;
    let none = AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.,
    };
    renderer.world_mut().insert_resource(none);
    let hdr = renderer.render_hdr(2).expect("HDR picture");
    // The mean light of a part of the wall, by its corners in the world.
    let per_unit = HEIGHT as f32 / shown;
    let mean = |[left, right]: [f32; 2], [low, high]: [f32; 2]| {
        let column = |x: f32| (WIDTH as f32 / 2.0 + (x - centre.x) * per_unit) as u32;
        let row = |y: f32| (HEIGHT as f32 / 2.0 - y * per_unit) as u32;
        let (mut sum, mut pixels) = (0.0, 0);
        for y in row(high)..row(low) {
            for x in column(left)..column(right) {
                sum += hdr.get_pixel(x, y).0[0];
                pixels += 1;
            }
        }
        sum / pixels as f32
    };
    // The middle of the shadow, clear of its soft border, and the wall above it.
    let across = [-3.7, -2.3];
    Some(mean(across, [-0.7, 0.7]) / mean(across, [1.6, 2.2]))
}

// REQ-RND-154, criterion 8
#[test]
fn req_rnd_154_a_cutout_casts_the_shadow_of_what_it_draws() {
    let opaque = json!({"pbrMetallicRoughness":{"metallicFactor":0,"roughnessFactor":1}});
    let opaque = write_gltf("opaque_card", json!({"materials":[opaque,opaque]}));
    let through = 1.0 - COVERED;
    // The shadow map has one size of texel on the squares. A picture of 256 texels has
    // texels about as large; one of 2,048 has eight to each, so the shadow pass reads its
    // smaller sizes, which keep their coverage, also under a colour factor.
    let fine = blades_of(8 * SIDE);
    let cards = [
        ("opaque", opaque, 0.0),
        (
            "blades",
            cut_model("blades_shadow", &blades(), 1.0),
            through,
        ),
        ("fine blades", cut_model("fine_shadow", &fine, 1.0), through),
        (
            "fine blades, factor 0.6",
            cut_model("fine_factor_shadow", &fine, 0.6),
            through,
        ),
        (
            "half, factor 0.6",
            cut_model("half_shadow", &half(), 0.6),
            0.5,
        ),
    ];
    for (name, model, expected) in &cards {
        let light = require_gpu!(light_in_shadow(model, 6.0));
        let what = format!("{name}: {light} of the sunlight reaches the wall");
        assert!((light - expected).abs() < 0.1, "{what}");
    }
}
