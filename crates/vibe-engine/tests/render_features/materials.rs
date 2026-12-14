//! PBR material parameters and textures.

use crate::common::*;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::renderer::{Bloom, BloomSettings, Material, RenderConfig, Smoothing};
use vibe_engine::scene::SceneBuilderExt;

/// Renders one cube that fills the middle of the screen with the material.
fn shoot(name: &str, material: Material) -> Option<Shot> {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.5, 4.0), Vec3::ZERO);
    let light = vibe_engine::renderer::DirectionalLight::new(
        Vec3::new(-0.4, -0.5, -1.0).normalize(),
        Vec3::ONE,
    );
    scene.sun(light.with_intensity(2.0));
    scene.cube(Vec3::ZERO, Vec3::splat(2.0), material);
    scene.shoot(name, &RenderConfig::default(), 1)
}

const LEFT: Vec3 = Vec3::new(-0.5, 0.0, 1.0);
const RIGHT: Vec3 = Vec3::new(0.5, 0.0, 1.0);

#[test]
fn base_color_is_visible() {
    for (index, name) in ["red", "green", "blue"].iter().enumerate() {
        let mut rgb = Vec3::splat(0.02);
        rgb[index] = 0.9;
        let shot = require_gpu!(shoot(&format!("base_{name}"), matte(rgb.x, rgb.y, rgb.z)));
        let color = shot.color(LEFT);
        let others = (color[(index + 1) % 3]).max(color[(index + 2) % 3]);
        assert!(
            color[index] > others + 0.2,
            "{name} cube looks like {color}"
        );
    }
}

#[test]
fn roughness_and_metallic_change_shading() {
    // A sphere always has a spot that mirrors the light towards the camera.
    let shoot = |name: &str, metallic: f32, roughness: f32| {
        let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 4.0), Vec3::ZERO);
        scene.sun(
            vibe_engine::renderer::DirectionalLight::new(Vec3::NEG_Z, Vec3::ONE)
                .with_intensity(2.0),
        );
        let material = Material {
            metallic,
            roughness,
            ..matte(0.3, 0.3, 0.3)
        };
        scene.sphere(Vec3::ZERO, 2.0, material);
        scene.shoot(name, &RenderConfig::default(), 1)
    };
    let rough = require_gpu!(shoot("rough", 0.0, 0.9));
    let smooth = require_gpu!(shoot("smooth", 0.0, 0.2));
    let metal = require_gpu!(shoot("metal", 1.0, 0.2));
    let highlight = Vec3::new(0.0, 0.0, 1.0);
    assert!(
        smooth.luma(highlight) > rough.luma(highlight) + 0.1,
        "a smooth sphere has no highlight"
    );
    let side = Vec3::new(0.0, 0.7, 0.71);
    let change = (smooth.color(side) - metal.color(side)).length();
    assert!(change > 0.05, "metallic has no effect: {change}");
}

/// Renders a sphere that mirrors the sun at its centre towards the camera.
fn sphere_in_the_sun(name: &str, material: Material, sun: f32) -> Option<Shot> {
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 4.0), Vec3::ZERO);
    let light = vibe_engine::renderer::DirectionalLight::new(Vec3::NEG_Z, Vec3::ONE);
    scene.sun(light.with_intensity(sun));
    scene.sphere(Vec3::ZERO, 2.0, material);
    scene.shoot(name, &RenderConfig::default(), 1)
}

#[test]
fn smooth_surfaces_have_a_bright_highlight() {
    for roughness in [0.1, 0.15, 0.2] {
        let material = Material {
            roughness,
            ..matte(0.1, 0.1, 0.1)
        };
        let name = format!("highlight_{roughness}");
        let shot = require_gpu!(sphere_in_the_sun(&name, material, 2.0));
        let highlight = shot.luma(Vec3::new(0.0, 0.0, 1.0));
        let beside = shot.luma(Vec3::new(0.35, 0.0, 0.937));
        assert!(
            highlight > beside + 0.3,
            "roughness {roughness}: highlight {highlight}, beside it {beside}"
        );
    }
}

#[test]
fn extreme_highlights_do_not_spoil_the_picture() {
    // The highlight is brighter than the HDR picture can store, and bloom spreads
    // what is stored.
    let mut scene = TestScene::new(Vec3::new(0.0, 0.0, 4.0), Vec3::ZERO);
    let light = vibe_engine::renderer::DirectionalLight::new(Vec3::NEG_Z, Vec3::ONE);
    scene.sun(light.with_intensity(1000.0));
    scene.sky().sphere(Vec3::ZERO, 2.0, mirror(Vec3::ONE));
    for taa in [false, true] {
        let mut config = RenderConfig {
            bloom: Bloom::Glow(BloomSettings::default()),
            ..Default::default()
        };
        if taa {
            config.smoothing = Smoothing::Temporal;
        }
        let shot = require_gpu!(scene.shoot(&format!("extreme_{taa}"), &config, 4));
        let highlight = shot.luma(Vec3::new(0.0, 0.0, 1.0));
        assert!(highlight > 0.9, "the highlight is {highlight}");
        let dark = (0..WIDTH * HEIGHT)
            .filter(|i| shot.color_at(i % WIDTH, i / WIDTH) == Vec3::ZERO)
            .count();
        assert_eq!(dark, 0, "{dark} pixels are black");
    }
}

#[test]
fn emissive_glows() {
    let shot = require_gpu!(shoot("emissive", glowing(Vec3::Y, 2.0)));
    let color = shot.color(LEFT);
    assert!(
        color.y > 0.7 && color.y > color.x + 0.3,
        "emissive looks like {color}"
    );
}

#[test]
fn base_color_texture_is_applied() {
    let path = split_texture("split_base", [255, 0, 0, 255], [0, 0, 255, 255]);
    let shot = require_gpu!(shoot(
        "tex_base",
        matte(1.0, 1.0, 1.0).with_base_color_texture(path)
    ));
    let (left, right) = (shot.color(LEFT), shot.color(RIGHT));
    assert!(
        left.x > left.z + 0.2 && right.z > right.x + 0.2,
        "got {left} and {right}"
    );
}

#[test]
fn metallic_roughness_texture_is_applied() {
    // glTF stores roughness in green and metallic in blue.
    let path = split_texture("split_mr", [0, 20, 255, 255], [0, 255, 0, 255]);
    let material = Material {
        metallic: 1.0,
        roughness: 1.0,
        ..matte(0.6, 0.6, 0.6)
    };
    let shot = require_gpu!(shoot(
        "tex_mr",
        material.with_metallic_roughness_texture(path)
    ));
    assert!(
        (shot.color(LEFT) - shot.color(RIGHT)).length() > 0.05,
        "halves look the same"
    );
}

#[test]
fn normal_map_and_its_scale_change_shading() {
    let path = split_texture("split_normal", [128, 128, 255, 255], [36, 128, 190, 255]);
    let material = matte(0.8, 0.8, 0.8).with_normal_texture(path);
    let full = require_gpu!(shoot("tex_normal", material.clone()));
    assert!(
        (full.luma(LEFT) - full.luma(RIGHT)).abs() > 0.03,
        "normal map has no effect"
    );
    let flat = require_gpu!(shoot(
        "tex_normal_scale0",
        Material {
            normal_scale: 0.0,
            ..material
        }
    ));
    assert!(
        (flat.luma(LEFT) - flat.luma(RIGHT)).abs() < 0.02,
        "normal_scale = 0 does not flatten the normal map"
    );
}

#[test]
fn emissive_texture_is_applied() {
    let path = split_texture("split_emissive", [255, 255, 255, 255], [0, 0, 0, 255]);
    let shot = require_gpu!(shoot(
        "tex_emissive",
        glowing(Vec3::ONE, 1.0).with_emissive_texture(path)
    ));
    assert!(
        shot.luma(LEFT) > shot.luma(RIGHT) + 0.3,
        "halves look the same"
    );
}

#[test]
fn ao_texture_is_applied() {
    let path = split_texture("split_ao", [255, 255, 255, 255], [0, 0, 0, 255]);
    let shot = require_gpu!(shoot("tex_ao", matte(0.8, 0.8, 0.8).with_ao_texture(path)));
    assert!(
        shot.luma(LEFT) > shot.luma(RIGHT) + 0.03,
        "halves look the same"
    );
}

#[test]
fn alpha_cutoff_cuts_holes() {
    let path = split_texture("split_alpha", [255, 0, 0, 255], [255, 0, 0, 0]);
    let material = matte(1.0, 1.0, 1.0)
        .with_base_color_texture(path)
        .with_alpha_cutoff(0.5);
    let shot = require_gpu!(shoot("alpha_cutoff", material));
    let (solid, hole) = (shot.color(LEFT), shot.color(RIGHT));
    assert!(solid.x > solid.z + 0.2, "solid half is not red: {solid}");
    assert!(
        hole.x < hole.z + 0.1,
        "transparent half is still drawn: {hole}"
    );
}

#[test]
fn transparent_material_shows_what_is_behind() {
    let shoot = |name: &str, alpha: f32| {
        let mut scene = TestScene::new(Vec3::new(0.0, 0.5, 6.0), Vec3::ZERO);
        scene.sun(sun_light());
        scene.cube(
            Vec3::new(0.0, 0.0, -2.0),
            Vec3::splat(2.0),
            glowing(Vec3::Y, 1.0),
        );
        let glass = Material {
            base_color: Vec4::new(1.0, 0.0, 0.0, alpha),
            ..matte(1.0, 0.0, 0.0)
        };
        scene.cube(Vec3::new(0.0, 0.0, 1.0), Vec3::new(2.0, 2.0, 0.1), glass);
        scene.shoot(name, &RenderConfig::default(), 1)
    };
    let point = Vec3::new(0.0, 0.0, 1.05);
    let opaque = require_gpu!(shoot("alpha_opaque", 1.0)).color(point);
    let glass = require_gpu!(shoot("alpha_glass", 0.3)).color(point);
    assert!(
        glass.y > opaque.y + 0.2,
        "nothing shows through: {opaque} vs {glass}"
    );
}

// REQ-RND-004
#[test]
fn normal_maps_follow_the_gltf_convention() {
    // Green above the middle tilts the surface towards the top of the image.
    // On the plane that is -Z, as V grows towards +Z.
    let path = split_texture("normal_up", [128, 230, 180, 255], [128, 230, 180, 255]);
    let shoot = |name: &str, direction: Vec3| {
        let mut scene = TestScene::new(Vec3::new(0.0, 6.0, 1.0), Vec3::ZERO);
        let light = vibe_engine::renderer::DirectionalLight::new(direction, Vec3::ONE);
        scene.sun(light.with_intensity(4.0));
        scene
            .doc
            .spawn_plane()
            .scale(6.0, 1.0, 6.0)
            .material(matte(0.5, 0.5, 0.5).with_normal_texture(path.clone()))
            .build();
        scene.shoot(name, &RenderConfig::default(), 1)
    };
    let from_top = require_gpu!(shoot("normal_from_top", Vec3::new(0.0, -0.5, 1.0)));
    let from_bottom = require_gpu!(shoot("normal_from_bottom", Vec3::new(0.0, -0.5, -1.0)));
    let (top, bottom) = (from_top.luma(Vec3::ZERO), from_bottom.luma(Vec3::ZERO));
    assert!(
        top > bottom + 0.1,
        "lit from the top {top}, bottom {bottom}"
    );
}

// REQ-RND-005
#[test]
fn detailed_textures_do_not_shimmer_in_the_distance() {
    // A fine black and white pattern. Far away it should blend to an even grey.
    let image = image::RgbaImage::from_fn(256, 256, |x, y| {
        let value = if (x + y) % 2 == 0 { 255 } else { 0 };
        image::Rgba([value, value, value, 255])
    });
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("checker.png");
    image.save(&path).expect("save texture");
    let pattern = Material {
        emissive: Vec3::ONE,
        ..matte(0.0, 0.0, 0.0)
    }
    .with_emissive_texture(path.to_string_lossy());

    let mut scene = TestScene::new(Vec3::new(0.0, 0.3, 30.0), Vec3::ZERO);
    scene.cube(Vec3::ZERO, Vec3::splat(8.0), pattern);
    let shot = require_gpu!(scene.shoot("mipmaps", &RenderConfig::default(), 1));
    let (x, y) = shot.pixel(Vec3::new(0.0, 0.0, 4.0));
    let values: Vec<_> = (0..40)
        .flat_map(|i| (0..40).map(move |j| (i, j)))
        .map(|(i, j)| shot.image.get_pixel(x - 20 + i, y - 20 + j).0[1])
        .collect();
    let (min, max) = (values.iter().min(), values.iter().max());
    let spread = max.expect("pixels") - min.expect("pixels");
    assert!(
        spread < 12,
        "the pattern flickers between {min:?} and {max:?}"
    );

    // Averaging has to happen in linear light: half of it, not half of the code.
    let mut plain = TestScene::new(Vec3::new(0.0, 0.3, 30.0), Vec3::ZERO);
    plain.cube(Vec3::ZERO, Vec3::splat(8.0), glowing(Vec3::splat(0.5), 1.0));
    let even = require_gpu!(plain.shoot("mipmaps_even", &RenderConfig::default(), 1));
    let point = Vec3::new(0.0, 0.0, 4.0);
    let error = (shot.luma(point) - even.luma(point)).abs();
    assert!(error < 0.02, "average brightness is off by {error}");
}

// REQ-RND-005
#[test]
fn odd_sized_textures_are_drawn() {
    for (width, height) in [(1, 1), (5, 1), (3, 64), (257, 129)] {
        let image = image::RgbaImage::from_pixel(width, height, image::Rgba([255, 0, 0, 255]));
        let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("odd_{width}x{height}.png"));
        image.save(&path).expect("save texture");
        let material = matte(1.0, 1.0, 1.0).with_base_color_texture(path.to_string_lossy());
        let shot = require_gpu!(shoot(&format!("odd_{width}x{height}"), material));
        let color = shot.color(LEFT);
        assert!(
            color.x > color.y + 0.2,
            "{width}x{height} looks like {color}"
        );
    }
}
