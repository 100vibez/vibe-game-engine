//! REQ-RND-093, criterion 5: the water's own colour is lit by the scene (issue #1374).
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, DirectionalLight, LevelWater, Material, QualityTier, RenderConfig, SunShadows,
};
use vibe_engine::scene::SceneBuilderExt;

/// The colour of the puddle that the issue was found with.
const MUD: Vec3 = Vec3::new(0.035, 0.030, 0.022);
/// On the ground, in the sun and in the shadow of the wall. The camera sees both.
const PLACES: [Vec3; 2] = [Vec3::new(-1., 0., 0.), Vec3::new(3., 0., 0.)];

/// What covers the ground of the scene.
#[derive(Clone, Copy)]
enum Ground {
    Water,
    Matt,
}

/// A yard with a wall beside it, whose shadow is three metres long.
fn yard(ground: Ground, color: Vec3, ev100: f32, sun: f32) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0., 5., 5.), Vec3::ZERO);
    let material = Material {
        roughness: 1.,
        ..matte(color.x, color.y, color.z)
    };
    let plane = scene.doc.spawn_plane().scale(40., 1., 40.);
    let plane = plane.material(material);
    match ground {
        Ground::Water => plane.component("LevelWater", &LevelWater { ripples: 0. }),
        Ground::Matt => plane,
    }
    .build();
    scene.cube(
        Vec3::new(5.5, 1.5, 0.),
        Vec3::new(1., 3., 20.),
        matte(0.5, 0.5, 0.5),
    );
    let light = DirectionalLight::new(Vec3::new(-1., -1., 0.).normalize(), Vec3::ONE);
    scene.sun(light.with_intensity(sun).with_shadows(true));
    scene.exposed(ev100);
    scene
}

/// The light at the two places, before tone mapping.
fn light(scene: &TestScene, config: &RenderConfig) -> Option<[Vec3; 2]> {
    let mut renderer: HeadlessRenderer = scene.renderer(config)?;
    let picture = renderer.render_hdr(4).expect("a picture");
    Some(PLACES.map(|place| {
        let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
        Vec3::from_slice(&picture.get_pixel(x, y).0[..3])
    }))
}

/// What the colour of the ground adds to the picture at the two places: the picture without
/// that of black ground, which has the same reflections.
fn own(ground: Ground, ev100: f32) -> Option<[Vec3; 2]> {
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        ..Default::default()
    };
    let [sunny, shady] = light(&yard(ground, MUD, ev100, 3.), &config)?;
    let [no_sunny, no_shady] = light(&yard(ground, Vec3::ZERO, ev100, 3.), &config)?;
    Some([sunny - no_sunny, shady - no_shady])
}

fn near(a: Vec3, b: Vec3, part: f32) -> bool {
    (a - b).abs().cmple(b.abs() * part).all()
}

// The table of the issue: the colour did not change with the exposure, and was far brighter
// than the same material that is no water.
#[test]
fn req_rnd_093_the_colour_of_water_is_lit_as_the_same_matt_ground() {
    let water = require_gpu!(own(Ground::Water, 0.));
    let matt = own(Ground::Matt, 0.).expect("same GPU");
    println!("water {water:?}, matt {matt:?}");
    for (water, matt) in water.into_iter().zip(matt) {
        assert!(matt.min_element() > 1e-4, "matt ground has light: {matt}");
        assert!(near(water, matt, 0.1), "water {water}, matt ground {matt}");
    }
    let [sunny, shady] = water;
    assert!(
        sunny.y > 2. * shady.y,
        "in the sun {sunny}, in the shadow {shady}"
    );
}

#[test]
fn req_rnd_093_the_colour_of_water_passes_through_the_exposure() {
    let bright = require_gpu!(own(Ground::Water, 0.));
    // Three stops are a factor of eight.
    let dark = own(Ground::Water, 3.).expect("same GPU");
    println!("bright {bright:?}, dark {dark:?}");
    for (bright, dark) in bright.into_iter().zip(dark) {
        assert!(bright.min_element() > 1e-4, "the water has light: {bright}");
        assert!(near(dark * 8., bright, 0.05), "{bright}, then {dark}");
    }
}

#[test]
fn req_rnd_093_water_does_not_glow_in_the_dark() {
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.);
    let scene = |sun| {
        let mut scene = yard(Ground::Water, MUD, 0., sun);
        // Without this a scene has a little light from all sides.
        let none = AmbientLight {
            color: Vec3::ZERO,
            intensity: 0.,
        };
        let entity = scene.doc.spawn("No ambient light");
        entity.component("AmbientLight", &none).build();
        scene
    };
    let dark = require_gpu!(light(&scene(0.), &config));
    let lit = light(&scene(3.), &config).expect("same GPU");
    println!("dark {dark:?}, lit {lit:?}");
    assert!(lit[0].min_element() > 1e-3, "the sun lights it: {lit:?}");
    assert!(dark.iter().all(|&l| l == Vec3::ZERO), "it glows: {dark:?}");
}
