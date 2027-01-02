//! How fine a probe is: as many texels as the scene asks for and the level of quality allows,
//! each the mean of four (REQ-RND-182).

use vibe_engine::renderer::ProbeDetail;

use super::*;

mod cost;

/// The camera near the wall at -Z, looking down at the mirror in front of it.
const NEAR: Vec3 = Vec3::new(0.0, 1.2, -1.2);
const DOWN: Vec3 = Vec3::new(0.0, 0.0, -2.1);
/// The height on the wall whose mirror image is looked at.
const AT: f32 = 1.0;

/// The room with a mirror as its floor and upright bars that glow on its dark wall at -Z: 13
/// of them, `wide` and a distance of `apart` from middle to middle. Its probe asks for `texels`.
fn barred_room(wide: f32, apart: f32, texels: u32) -> TestScene {
    let dark = glow(Vec3::splat(0.02));
    let walls = [(); 5].map(|()| dark.clone());
    let mut scene = room((NEAR, DOWN), metal(0.0), walls);
    for bar in -6..=6 {
        let place = Vec3::new(bar as f32 * apart, HEIGHT / 2.0, -HALF);
        let size = Vec3::new(wide, HEIGHT, 0.01);
        scene.cube(place, size, glow(Vec3::ONE));
    }
    let size = Vec3::new(2.0 * HALF, HEIGHT, 2.0 * HALF);
    let probe = ReflectionProbe::new(size.x, size.y, size.z)
        .with_border(0.5)
        .with_texels(texels);
    let doc = &mut scene.doc;
    doc.spawn("Probe")
        .position_vec(Vec3::new(0.0, HEIGHT / 2.0, 0.0))
        .component("ReflectionProbe", &probe)
        .build();
    scene
}

/// A frame with the probe drawn at `detail`.
fn at_detail(scene: &TestScene, detail: ProbeDetail, name: &str) -> Option<image::Rgba32FImage> {
    let config = RenderConfig {
        probe_detail: detail,
        ..Default::default()
    };
    let mut renderer = lit_by_sky(scene, config)?;
    Some(shoot(&mut renderer, SETTLED, name))
}

/// The light that the floor mirrors from the place `x` along the wall.
fn mirrored_at(scene: &TestScene, image: &image::Rgba32FImage, x: f32) -> f32 {
    let floor = mirrored(scene.eye, Vec3::new(x, AT, -HALF));
    let (x, y) = scene.pixel(floor, WIDTH, HEIGHT_PX);
    image.get_pixel(x, y).0[1]
}

/// How much brighter the middles of the bars are in the mirror than the middles of the gaps, as
/// a part of the light of a bar.
fn told_apart(scene: &TestScene, image: &image::Rgba32FImage, apart: f32) -> f32 {
    let mean = |first: f32| {
        let places = (0..12).map(|i| (i as f32 - 6.0 + first) * apart);
        places.map(|x| mirrored_at(scene, image, x)).sum::<f32>() / 12.0
    };
    mean(0.0) - mean(0.5)
}

// REQ-RND-182, criterion 1
#[test]
fn req_rnd_182_a_mirror_shows_bars_that_128_texels_do_not_hold() {
    let apart = 0.07;
    let asked = barred_room(apart / 2.0, apart, 512);
    let high = ProbeDetail::of(QualityTier::High);
    let fine = require_gpu!(at_detail(&asked, high, "bars_512"));
    let usual = barred_room(apart / 2.0, apart, 128);
    let coarse = at_detail(&usual, high, "bars_128").expect("there is a GPU");
    let (fine, coarse) = (
        told_apart(&asked, &fine, apart),
        told_apart(&usual, &coarse, apart),
    );
    println!("bars against gaps: {fine} with 512 texels, {coarse} with 128");
    assert!(fine > 0.7, "512 texels tell the bars apart by {fine}");
    assert!(coarse < 0.5 * fine, "128 texels do it by {coarse}");
}

// REQ-RND-182, criterion 2
#[test]
fn req_rnd_182_the_level_of_quality_has_the_last_word() {
    let asked = barred_room(0.035, 0.07, 512);
    let low = ProbeDetail::of(QualityTier::Low);
    let held = require_gpu!(at_detail(&asked, low, "bars_low"));
    let usual = barred_room(0.035, 0.07, 128);
    let as_before = at_detail(&usual, low, "bars_low_usual").expect("there is a GPU");
    assert!(held == as_before, "Low draws more than 128 texels");
}

// REQ-RND-182, criterion 2
#[test]
fn req_rnd_182_a_scene_that_asks_for_nothing_is_the_same_at_every_level() {
    let scene = barred_room(0.035, 0.07, 128);
    let low = ProbeDetail::of(QualityTier::Low);
    let before = require_gpu!(at_detail(&scene, low, "usual_low"));
    for tier in [QualityTier::Medium, QualityTier::High, QualityTier::Ultra] {
        let found = at_detail(&scene, ProbeDetail::of(tier), "usual").expect("there is a GPU");
        assert!(found == before, "{tier:?} draws another picture");
    }
}

// REQ-RND-182, criterion 3
#[test]
fn req_rnd_182_bars_thinner_than_a_texel_are_equally_bright() {
    let apart = 0.16;
    let scene = barred_room(0.01, apart, 256);
    let uneven = |twice: bool| {
        let detail = ProbeDetail { most: 256, twice };
        let image = at_detail(&scene, detail, &format!("thin_{twice}"))?;
        // All the light of each bar in the mirror, across the bar.
        let bars = (-5..=5).map(|bar| {
            let across = (-16..=16).map(|i| bar as f32 * apart + i as f32 * apart / 33.0);
            across.map(|x| mirrored_at(&scene, &image, x)).sum::<f32>()
        });
        let light: Vec<f32> = bars.collect();
        let mean = light.iter().sum::<f32>() / light.len() as f32;
        let off = light.iter().map(|bar| (bar - mean).abs()).sum::<f32>();
        Some(off / light.len() as f32 / mean)
    };
    let once = require_gpu!(uneven(false));
    let twice = uneven(true).expect("there is a GPU");
    println!("the bars differ from their mean by {once} with one sample, {twice} with four");
    assert!(
        twice < 0.6 * once,
        "{twice} with four samples, {once} with one"
    );
}
