//! Compressed textures (REQ-RND-025).

use std::path::PathBuf;

use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::render::TextureCompression;
use vibe_engine::renderer::{DirectionalLight, Material, RenderPipelineConfig};

const LEFT: Vec3 = Vec3::new(-0.5, 0.0, 1.0);
const RIGHT: Vec3 = Vec3::new(0.5, 0.0, 1.0);
const LOW: Vec3 = Vec3::new(-0.5, -0.8, 1.0);

/// Writes a picture with soft waves, whose right half is transparent if asked for.
fn waves(name: &str, side: u32, transparent_half: bool) -> String {
    let wave = |t: f32| ((t.sin() * 0.4 + 0.5) * 255.0) as u8;
    let image = image::RgbaImage::from_fn(side, side, |x, y| {
        let alpha = if transparent_half && x >= side / 2 {
            0
        } else {
            255
        };
        let (x, y) = (x as f32, y as f32);
        image::Rgba([wave(x * 0.05), wave(y * 0.07), wave((x + y) * 0.03), alpha])
    });
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}_{side}.png"));
    image.save(&path).expect("save texture");
    path.to_string_lossy().into_owned()
}

/// Draws a cube with textures of every kind.
fn shoot(name: &str, side: u32, compression: TextureCompression) -> Option<Shot> {
    let material = Material {
        alpha_cutoff: Some(0.5),
        ..matte(1.0, 1.0, 1.0)
            .with_base_color_texture(waves("texture_colour", side, true))
            .with_metallic_roughness_texture(waves("texture_surface", side, false))
    };
    let mut scene = TestScene::new(Vec3::new(0.0, 0.5, 4.0), Vec3::ZERO);
    let light = DirectionalLight::new(Vec3::new(-0.4, -0.5, -1.0).normalize(), Vec3::ONE);
    scene.sun(light.with_intensity(2.0));
    scene.cube(Vec3::ZERO, Vec3::splat(2.0), material);
    let mut renderer = scene.renderer_with(&RenderPipelineConfig::default(), compression)?;
    Some(scene.shoot_with(&mut renderer, name, 1))
}

// REQ-RND-025, criteria 6 and 7. The larger size is compressed on the GPU.
#[test]
fn every_encoder_draws_what_the_uncompressed_texture_shows() {
    for side in [64, 256] {
        let name = |encoder: &str| format!("textures_{encoder}_{side}");
        let plain = require_gpu!(shoot(&name("off"), side, TextureCompression::Off));
        // The waves give the solid half different colours at different heights.
        let (top, bottom) = (plain.color(LEFT), plain.color(LOW));
        assert!(top.distance(bottom) > 0.1, "the picture shows no texture");
        // The sky is seen through the transparent half.
        let hole = plain.color(RIGHT);
        for (encoder, compression) in [
            ("block_compression", TextureCompression::BlockCompression),
            ("texture_compressor", TextureCompression::TextureCompressor),
        ] {
            let shot = require_gpu!(shoot(&name(encoder), side, compression));
            let difference = shot.difference(&plain);
            assert!(difference < 0.01, "{encoder} at {side}: {difference}");
            assert!(
                shot.color(RIGHT).distance(hole) < 0.02,
                "{encoder} at {side}: the transparent half is drawn"
            );
        }
    }
}

// REQ-RND-025, criterion 12
#[test]
fn a_size_that_has_no_whole_blocks_is_drawn_as_it_is() {
    let plain = require_gpu!(shoot("textures_odd_off", 258, TextureCompression::Off));
    for compression in [
        TextureCompression::BlockCompression,
        TextureCompression::TextureCompressor,
    ] {
        let shot = require_gpu!(shoot("textures_odd", 258, compression));
        assert_eq!(shot.changed_pixels(&plain), 0);
    }
}
