//! Materials that hide the repeats of their textures (REQ-RND-085).
//!
//! The wall of these tests fills a square picture: 16 repeats of a picture of 64 pixels, one
//! pixel of the screen for each.

use std::path::PathBuf;

use crate::common::*;
use crate::gpu_driver;
use crate::texture_settings::{nearest, reader, vmeta};
use vibe_engine::assets::{ImportSettings, TextureEdges};
use vibe_engine::math::{Vec2, Vec3};
use vibe_engine::render::{HeadlessRenderer, TextureCompression, TextureSettings};
use vibe_engine::renderer::{
    Bloom, DirectionalLight, Material, RenderConfig, Smoothing, Surface, TextureMapping,
    Tonemapping,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

/// Pixels along one repeat, and along the picture.
const REPEAT: usize = 64;
const SIZE: usize = 16 * REPEAT;

/// Writes a picture of one repeat and returns its path.
fn picture(name: &str, color: impl Fn(u32, u32) -> [u8; 3]) -> Option<String> {
    let image =
        image::RgbImage::from_fn(REPEAT as u32, REPEAT as u32, |x, y| image::Rgb(color(x, y)));
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("hidden_{name}.png"));
    image.save(&path).expect("save texture");
    Some(path.to_string_lossy().into_owned())
}

/// Whether a pixel is in the square in the middle, of 24 by 24 pixels.
fn in_square(x: u32, y: u32) -> bool {
    (20..44).contains(&x) && (20..44).contains(&y)
}

/// The light square on dark grey of the requirement: 0.8 and 0.2 of the light.
fn square(x: u32, y: u32) -> [u8; 3] {
    [if in_square(x, y) { 231 } else { 124 }; 3]
}

fn plain(surface: Surface) -> RenderConfig {
    let mut config = RenderConfig::default();
    config.surface = surface;
    config.smoothing = Smoothing::None;
    config.bloom = Bloom::None;
    config.tonemapping = Tonemapping::None;
    config.debug.uniform_sky = Some(0.0);
    config
}

/// A renderer that looks straight at a wall of `material`, `repeats` of which cross the picture.
/// Without a `sun`, only the sky of `config` lights it.
fn wall(
    config: &RenderConfig,
    material: Material,
    repeats: f32,
    sun: Option<Vec3>,
) -> Option<HeadlessRenderer> {
    let mut doc = SceneDocument::new("hidden repeats");
    doc.spawn("Camera")
        .position(0.0, 0.0, 10.0)
        .camera_orthographic(repeats)
        .build();
    // A scene without any light gets a sun, of which a black wall mirrors 0.008. With that, 0.2 was
    // 0.2096 on an Apple M5, and 0.2106 on Mesa's software driver, which reads 124 of 255 as 0.2024
    // and not as 0.2016. So a wall without a sun has one that gives no light.
    let (direction, intensity) = sun.map_or((Vec3::NEG_Z, 0.0), |sun| (sun.normalize(), 2.0));
    let light = DirectionalLight::new(direction, Vec3::ONE).with_intensity(intensity);
    doc.spawn("Sun")
        .component("DirectionalLight", &light)
        .build();
    doc.spawn("Wall")
        .scale(repeats * 2.0, repeats * 2.0, 1.0)
        .mesh_cube()
        .material(Material {
            texture_mapping: TextureMapping::Box,
            uv_scale: Vec2::ONE,
            ..material
        })
        .build();
    let textures = TextureSettings {
        compression: TextureCompression::Off,
        folder: None,
        ..Default::default()
    };
    let size = SIZE as u32;
    gpu_driver::open(|| {
        HeadlessRenderer::with_textures(doc.clone(), config.clone(), &textures, size, size)
    })
}

fn hide(renderer: &mut HeadlessRenderer, on: bool) {
    let world = renderer.world_mut();
    for mut material in world.query::<&mut Material>().iter_mut(world) {
        material.hide_repeats = on;
    }
}

/// The light of each pixel with the repeats shown, and with them hidden.
fn both(renderer: &mut HeadlessRenderer) -> [Vec<Vec3>; 2] {
    [false, true].map(|on| {
        hide(renderer, on);
        let picture = renderer.render_hdr(2).expect("frame should render");
        let light = |pixel: &image::Rgba<f32>| Vec3::new(pixel.0[0], pixel.0[1], pixel.0[2]);
        picture.pixels().map(light).collect()
    })
}

fn mean(light: &[Vec3]) -> Vec3 {
    light.iter().sum::<Vec3>() / light.len() as f32
}

fn deviation(light: &[Vec3]) -> Vec3 {
    let mean = mean(light);
    let squares: Vec3 = light.iter().map(|one| (*one - mean) * (*one - mean)).sum();
    (squares / light.len() as f32).map(f32::sqrt)
}

fn apart_from(one: &[Vec3], other: &[Vec3]) -> f32 {
    let pairs = one.iter().zip(other);
    pairs
        .map(|(a, b)| (*a - *b).abs().max_element())
        .fold(0.0, f32::max)
}

/// The mean difference between pixels that lie one repeat apart, across and down.
fn one_repeat_apart(light: &[Vec3]) -> [f32; 2] {
    [(REPEAT, 0), (0, REPEAT)].map(|(right, down)| {
        let (mut sum, mut count) = (0.0, 0);
        for y in 0..SIZE - down {
            for x in 0..SIZE - right {
                let other = light[(y + down) * SIZE + x + right];
                sum += f64::from((light[y * SIZE + x] - other).abs().element_sum() / 3.0);
                count += 1;
            }
        }
        (sum / f64::from(count)) as f32
    })
}

/// A black wall that shines with the square.
fn shining_square() -> Material {
    Material {
        emissive: Vec3::ONE,
        emissive_intensity: 1.0,
        emissive_texture: picture("square", square),
        ..matte(0.0, 0.0, 0.0)
    }
}

/// Criterion 4: the pattern does not come back one repeat further, and the picture keeps its
/// brightness and its contrast.
#[test]
fn req_rnd_085_a_mark_does_not_come_back_one_repeat_further() {
    for surface in [Surface::Forward, Surface::Deferred] {
        let config = plain(surface);
        let mut renderer = require_gpu!(wall(&config, shining_square(), 16.0, None));
        let [off, on] = both(&mut renderer);

        let dark = off[0];
        let light = off[32 * SIZE + 32];
        assert!(dark.abs_diff_eq(Vec3::splat(0.2), 0.01), "dark is {dark}");
        assert!(
            light.abs_diff_eq(Vec3::splat(0.8), 0.01),
            "light is {light}"
        );
        for (axis, (off, on)) in one_repeat_apart(&off)
            .into_iter()
            .zip(one_repeat_apart(&on))
            .enumerate()
        {
            assert!(
                off <= 0.001,
                "{surface:?}, axis {axis}: {off} with the repeats shown"
            );
            assert!(
                on >= 0.05,
                "{surface:?}, axis {axis}: {on} with the repeats hidden"
            );
        }
        let moved = (mean(&on) - mean(&off)).abs().max_element();
        assert!(moved <= 0.02, "{surface:?}: the mean moved by {moved}");
        let kept = (deviation(&on) / deviation(&off)).min_element();
        assert!(kept >= 0.8, "{surface:?}: {kept} of the contrast is left");
    }
}

/// Criterion 6: maps of one colour look the same everywhere, near and far, so that no line shows
/// where the parts meet. A normal map without bumps stays flat (criterion 5).
#[test]
fn req_rnd_085_maps_without_marks_show_no_boundary() {
    let material = Material {
        base_color_texture: picture("even", |_, _| [180, 120, 60]),
        metallic_roughness_texture: picture("even_rough", |_, _| [255, 200, 0]),
        normal_texture: picture("flat", |_, _| [128, 128, 255]),
        ..matte(1.0, 1.0, 1.0)
    };
    let sun = Some(Vec3::new(-1.0, -0.3, -0.4));
    for surface in [Surface::Forward, Surface::Deferred] {
        for repeats in [16.0, 128.0] {
            let config = plain(surface);
            let mut renderer = require_gpu!(wall(&config, material.clone(), repeats, sun));
            let [off, on] = both(&mut renderer);
            let pairs = off.iter().zip(&on);
            let most = pairs.map(|(a, b)| (*a - *b).abs().max_element());
            let most = most.fold(0.0, f32::max);
            assert!(
                most <= 1.0 / 255.0,
                "{surface:?}, {repeats} repeats: {most}"
            );
        }
    }
}

/// Criterion 3: all maps are shown from the same places. The light square of the base colour is
/// also what shines, so a pixel is light in both or in neither.
#[test]
fn req_rnd_085_all_maps_stay_together() {
    let red = Material {
        emissive: Vec3::X,
        emissive_intensity: 1.0,
        emissive_texture: picture("together_glow", square),
        base_color_texture: picture("together_color", |x, y| {
            let light = square(x, y)[0];
            [0, light, 0]
        }),
        ..matte(1.0, 1.0, 1.0)
    };
    for surface in [Surface::Forward, Surface::Deferred] {
        let mut config = plain(surface);
        config.debug.uniform_sky = Some(1.0);
        let mut renderer = require_gpu!(wall(&config, red.clone(), 16.0, None));
        let [off, on] = both(&mut renderer);
        // The surface also shines a little by itself in red, by the same amount everywhere.
        let (dark, light) = (off[0], off[32 * SIZE + 32]);
        let share = (light.y - dark.y) / (light.x - dark.x);
        let apart = on.iter().map(|one| {
            let expected = dark.y + (one.x - dark.x) * share;
            (one.y - expected).abs()
        });
        let most = apart.fold(0.0, f32::max);
        assert!(
            share > 0.1,
            "{surface:?}: both maps must be visible, {share}"
        );
        assert!(most < 0.02, "{surface:?}: the maps are {most} apart");
    }
}

/// Criterion 5: a bump stays under its mark and keeps its direction. The left half of each square
/// leans to the left, is red and shines blue. Where the picture shines with all of the blue, it
/// shows nothing but left halves, and they have to be lit as with the repeats shown.
#[test]
fn req_rnd_085_a_bump_stays_under_its_mark_and_keeps_its_direction() {
    let halves = |left: [u8; 3], right: [u8; 3], around: [u8; 3]| {
        move |x: u32, y: u32| match (in_square(x, y), x < 32) {
            (true, true) => left,
            (true, false) => right,
            _ => around,
        }
    };
    let normals = halves([64, 128, 238], [192, 128, 238], [128, 128, 255]);
    let bumps = Material {
        normal_texture: picture("bumps", normals),
        base_color_texture: picture("bump_colors", halves([255, 0, 0], [0, 255, 0], [0; 3])),
        emissive: Vec3::Z,
        emissive_intensity: 1.0,
        emissive_texture: picture("bump_glow", halves([255; 3], [0; 3], [0; 3])),
        ..matte(1.0, 1.0, 1.0)
    };
    for surface in [Surface::Forward, Surface::Deferred] {
        let mut lit = Vec::new();
        for across in [1.0, -1.0] {
            let sun = Some(Vec3::new(across, 0.0, -0.6));
            let mut renderer = require_gpu!(wall(&plain(surface), bumps.clone(), 16.0, sun));
            let [off, on] = both(&mut renderer);
            let expected = off[32 * SIZE + 24];
            let left = |one: &&Vec3| one.z > expected.z * 0.998;
            let found: Vec<_> = on.iter().filter(left).collect();
            let share = found.len() as f32 / off.iter().filter(left).count() as f32;
            assert!(
                share > 0.5,
                "{surface:?}: only {share} of the left halves are whole"
            );
            for one in found {
                let apart = (*one - expected).abs().max_element();
                assert!(apart < 0.01, "{surface:?}: {one} in place of {expected}");
            }
            lit.push(expected.x);
        }
        assert!(
            lit[0] > lit[1] * 1.5,
            "{surface:?}: the sun must matter, {lit:?}"
        );
    }
}

/// Criterion 5: both paths put the copies at the same places and light them the same. A pixel may
/// differ by 2 of 255 more than it does with the repeats shown.
#[test]
fn req_rnd_085_forward_and_deferred_agree() {
    let slopes = |x: u32, _| [if x < 32 { 64 } else { 192 }, 128, 238];
    let material = Material {
        base_color_texture: picture("paths_color", square),
        normal_texture: picture("paths_bumps", slopes),
        emissive: Vec3::splat(0.2),
        emissive_intensity: 1.0,
        emissive_texture: picture("paths_glow", square),
        ..matte(1.0, 1.0, 1.0)
    };
    let sun = Some(Vec3::new(-1.0, -0.3, -0.6));
    let mut pictures = Vec::new();
    for surface in [Surface::Forward, Surface::Deferred] {
        let mut renderer = require_gpu!(wall(&plain(surface), material.clone(), 16.0, sun));
        pictures.push(both(&mut renderer));
    }
    let apart = |on: usize| {
        let pairs = pictures[0][on].iter().zip(&pictures[1][on]);
        pairs.map(|(a, b)| (*a - *b).abs().max_element())
    };
    let raw = [0, 1].map(|on| apart(on).fold(0.0, f32::max));
    let more = apart(1).zip(apart(0)).map(|(on, off)| on - off);
    let more = more.fold(0.0, f32::max);
    assert!(
        more <= 2.0 / 255.0,
        "{more} more; largest, off and on: {raw:?}"
    );
    let changed = apart_from(&pictures[0][0], &pictures[0][1]);
    assert!(changed > 0.1, "the option must matter: {changed}");
}

/// Criterion 2: a cut-out, even with a cutoff of zero, and a transparent material are drawn as with
/// the option off, bit for bit.
#[test]
fn req_rnd_085_excluded_materials_are_drawn_as_before() {
    let excluded = [
        Material {
            alpha_cutoff: Some(0.0),
            ..shining_square()
        },
        Material {
            base_color: vibe_engine::math::Vec4::new(0.0, 0.0, 0.0, 0.99),
            ..shining_square()
        },
    ];
    for material in excluded {
        let config = plain(Surface::Deferred);
        let mut renderer = require_gpu!(wall(&config, material, 16.0, None));
        let [off, on] = both(&mut renderer);
        let changed = off.iter().zip(&on).filter(|(off, on)| off != on);
        assert_eq!(changed.count(), 0, "pixels that changed");
    }
}

/// Criterion 2: one map that is clamped at its edges, not filtered or without smaller versions
/// is enough for the whole material to be drawn as with the option off.
#[test]
fn req_rnd_085_one_map_with_other_settings_excludes_the_material() {
    let cases = [
        (None, false),
        (Some(nearest()), true),
        (
            Some(ImportSettings {
                edges: Some(TextureEdges::Clamp),
                ..Default::default()
            }),
            true,
        ),
        (
            Some(ImportSettings {
                generate_mips: Some(false),
                ..Default::default()
            }),
            true,
        ),
    ];
    let bytes = |name: &str| {
        let path = picture(name, square).expect("a path");
        std::fs::read(path).expect("the picture was written")
    };
    for (settings, is_excluded) in cases {
        let mut files = vec![("color.png", bytes("one")), ("rough.png", bytes("other"))];
        let what = format!("{settings:?}");
        files.extend(settings.map(|settings| ("rough.png.vmeta", vmeta(settings))));
        let material = Material {
            emissive_texture: Some("color.png".to_owned()),
            metallic_roughness_texture: Some("rough.png".to_owned()),
            ..shining_square()
        };
        let config = plain(Surface::Deferred);
        let mut renderer = require_gpu!(wall(&config, material, 16.0, None));
        renderer.world_mut().insert_resource(reader(&files));
        let [off, on] = both(&mut renderer);
        assert_eq!(off == on, is_excluded, "{what}");
    }
}
