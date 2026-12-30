//! REQ-RND-163: what a viewer gets of water with a bed on each level of quality.
use crate::common::*;
use crate::ray_hardware;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::rays::RayPreference;
use vibe_engine::renderer::{
    AmbientLight, DirectionalLight, LampShadows, LevelWater, Material, PointLight, QualityTier,
    RenderConfig, WaterBed, WaterDepth, WaterReflection,
};
use vibe_engine::scene::SceneBuilderExt;

/// Medium and High have the same water.
const LEVELS: [QualityTier; 3] = [QualityTier::Low, QualityTier::Medium, QualityTier::Ultra];

fn config(tier: QualityTier) -> RenderConfig {
    RenderConfig {
        water_reflection: WaterReflection::of(tier),
        water_bed: WaterBed::of(tier),
        ..Default::default()
    }
}

fn lay_water(scene: &mut TestScene, size: f32, depth: &WaterDepth, ripples: f32) {
    let sheet = scene.doc.spawn_plane().scale(size, 1., size);
    let sheet = sheet.material(Material {
        roughness: 0.1,
        ..matte(0.03, 0.05, 0.04)
    });
    let sheet = sheet.component("LevelWater", &LevelWater { ripples });
    sheet.component("WaterDepth", depth).build();
}

/// Saves pictures of one size side by side for review.
fn save_row(pictures: &[image::RgbaImage], name: &str) {
    let mut row = image::RgbaImage::new(WIDTH * pictures.len() as u32, HEIGHT);
    for (i, picture) in pictures.iter().enumerate() {
        image::imageops::replace(&mut row, picture, i64::from(WIDTH) * i as i64, 0);
    }
    let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("../render-tests");
    std::fs::create_dir_all(&folder).expect("a folder");
    row.save(folder.join(name)).expect("a picture");
}

/// A bed of sand 15 cm below clear water, half of it in the shadow of a board under a wide lamp.
fn half_shaded(is_water: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0., 5., 5.), Vec3::new(0., -0.15, 0.));
    let bed = scene.doc.spawn_plane().scale(40., 1., 40.);
    let bed = bed.position(0., -0.15, 0.);
    bed.material(matte(0.5, 0.42, 0.3)).build();
    if is_water {
        let clear = WaterDepth {
            loss: [0.35, 0.07, 0.05],
            deepest: 0.15,
            ..Default::default()
        };
        lay_water(&mut scene, 30., &clear, 0.);
    }
    let board = Vec3::new(-1.5, 1.35, 0.);
    scene.cube(board, Vec3::new(3., 0.05, 2.), matte(0.5, 0.5, 0.5));
    let lamp = PointLight {
        radius: 0.4,
        cast_shadows: true,
        ..PointLight::new(Vec3::ONE, 12.).with_intensity(60.)
    };
    let entity = scene.doc.spawn("Lamp").position(0., 2.85, 0.);
    entity.component("PointLight", &lamp).build();
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.));
    let none = AmbientLight {
        intensity: 0.,
        ..Default::default()
    };
    let around = scene.doc.spawn("Around");
    around.component("AmbientLight", &none).build();
    scene
}

/// The green light across the edge of a shadow.
struct Edge {
    /// From 0 for the least to 1 for the most.
    parts: Vec<f32>,
    /// The most, which is beside the shadow.
    most: f32,
    picture: image::RgbaImage,
}

fn edge(scene: &TestScene, config: &RenderConfig) -> Option<Edge> {
    let mut renderer = scene.renderer(config)?;
    // The shadow of the rays comes in within eight frames after its scene is made.
    let picture = renderer.render_hdr(40).expect("a picture");
    let at = |step: i32| {
        let place = Vec3::new(step as f32 * 0.1, -0.15, 0.);
        let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
        picture.get_pixel(x, y).0[1]
    };
    let light: Vec<f32> = (-12..=12).map(at).collect();
    // The least and the most of some numbers say nothing about one that is none.
    assert!(light.iter().all(|light| light.is_finite() && *light > 0.));
    let least = light.iter().copied().fold(f32::MAX, f32::min);
    let most = light.iter().copied().fold(0., f32::max);
    assert!(most > least + 0.01, "there is no shadow");
    let parts = light.iter().map(|light| (light - least) / (most - least));
    Some(Edge {
        parts: parts.collect(),
        most,
        picture: renderer.render(1).expect("a picture"),
    })
}

// The water reads the shadow maps for its own light and the bed has the shadow of the rays. In
// clear shallow water it is the bed that is seen, so its soft edge is what a viewer gets.
#[test]
fn req_rnd_163_a_wide_lamps_shadow_has_its_soft_edge_in_clear_shallow_water() {
    if !ray_hardware::is_there("REQ-RND-163, a soft lamp shadow under water,") {
        return;
    }
    let with = |tier, ray_shadows| RenderConfig {
        lamp_shadows: LampShadows::of(QualityTier::High),
        ray_shadows,
        ..config(tier)
    };
    let rays = Some(RayPreference::Hardware);
    let bed = require_gpu!(edge(&half_shaded(false), &with(QualityTier::High, rays)));
    let off = |other: &Edge| {
        let parts = other.parts.iter().zip(&bed.parts);
        parts.map(|(a, b)| (a - b).abs()).fold(0., f32::max)
    };
    let maps = with(QualityTier::High, None);
    let maps = edge(&half_shaded(false), &maps).expect("same GPU");
    println!("the edge by the maps is {:.3} off", off(&maps));
    assert!(off(&maps) > 0.2, "rays and maps give the same shadow");
    let mut pictures = vec![bed.picture.clone()];
    for tier in LEVELS {
        let water = edge(&half_shaded(true), &with(tier, rays)).expect("same GPU");
        let left = water.most / bed.most;
        println!(
            "{tier:?}: the edge is {:.3} off, {left:.3} of the light",
            off(&water)
        );
        assert!((0.5..0.98).contains(&left), "there is no water");
        assert!(off(&water) < 0.05);
        pictures.push(water.picture);
    }
    save_row(
        &pictures,
        "req_rnd_163_soft_shadow_bare_low_medium_ultra.png",
    );
}

/// A pond whose bed falls from 1 m above the water to 3 m below it, with a post and stones, seen
/// from `far` metres.
fn pond(far: f32, is_water: bool) -> TestScene {
    let eye = Vec3::new(0., 1.5 + far * 0.12, far);
    let mut scene = TestScene::new(eye, Vec3::ZERO);
    // 4 m over 40 m, with the shore at -10 m.
    let slope = scene.doc.spawn_plane().scale(80., 1., 90.);
    let slope = slope
        .position(0., -1., 0.)
        .rotation_euler(0., 0., -(0.1f32.atan()));
    slope.material(matte(0.5, 0.42, 0.3)).build();
    if is_water {
        let depths = [-1f32, 0., 1., 2., 3.].map(|depth| depth / 3.);
        let map = image::RgbaImage::from_fn(5, 2, |x, _| {
            let depth = depths[x as usize];
            let root = (depth.abs().sqrt() * 255.).round() as u8;
            let (red, blue) = if depth >= 0. { (root, 0) } else { (0, root) };
            image::Rgba([red, 0, blue, 255])
        });
        let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("water_slope.png");
        map.save(&file).expect("a picture");
        let depth = WaterDepth {
            loss: [0.9, 0.4, 0.5],
            deepest: 3.,
            map: Some(file.to_string_lossy().into_owned()),
            corner: [-0.5, -0.5],
            size: [1., 1.],
            ..Default::default()
        };
        lay_water(&mut scene, 40., &depth, 1.);
    }
    scene.cube(
        Vec3::new(2., 0., 2.),
        Vec3::new(0.3, 4., 0.3),
        matte(0.6, 0.2, 0.1),
    );
    for x in [-9., -6., -2.] {
        scene.sphere(Vec3::new(x, -0.4, 3.), 0.6, matte(0.4, 0.4, 0.4));
    }
    scene.sun(sun_light());
    scene.sky();
    scene
}

// The camera of a walker, of a car on the bank and of a road above the water.
#[test]
fn req_rnd_163_each_level_shows_the_bed_near_and_covers_it_far_from_the_shore() {
    let places = [Vec3::new(-9.8, 0., 0.), Vec3::new(9., 0., 0.)];
    for far in [10., 30., 80.] {
        let seen = |is_water, tier| {
            let scene = pond(far, is_water);
            let mut renderer = scene.renderer(&config(tier))?;
            let picture = renderer.render_hdr(6).expect("a picture");
            assert!(picture.as_raw().iter().all(|light| light.is_finite()));
            let light = places.map(|place| {
                let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
                picture.get_pixel(x, y).0
            });
            Some((light, renderer.render(1).expect("a picture")))
        };
        let (bare, picture) = require_gpu!(seen(false, QualityTier::High));
        let mut pictures = vec![picture];
        for tier in LEVELS {
            let (light, picture) = seen(true, tier).expect("same GPU");
            println!("{far} m {tier:?}: {light:.3?}, bare {bare:.3?}");
            let red = |light: [f32; 4]| light[0] / light[1];
            assert!(
                red(light[1]) < 0.9 * red(bare[1]),
                "deep water as red as sand"
            );
            // From farther away the water mirrors more, so this holds for a walker alone.
            let off = (light[0][1] / bare[0][1] - 1.).abs();
            assert!(off.is_finite());
            assert!(far > 10. || off < 0.1, "2 cm of water hide the bed");
            pictures.push(picture);
        }
        save_row(&pictures, &format!("req_rnd_163_pond_{far}_m.png"));
    }
}
