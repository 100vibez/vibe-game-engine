//! REQ-RND-171: a body takes the even and the mirrored light of the sky from the road under
//! and behind it, also where no camera sees its underside (#1744).

use vibe_engine::math::Vec3;
use vibe_engine::prelude::Transform;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, BodyShade, DirectionalLight, LampShadows, Material, Occlusion, PointLight,
    QualityTier, Reflections, RenderConfig, SunShadows, Surface,
};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;
use crate::surface_looks::{renderer, SIZE};

/// The body: a black box, 0.25 m over the road.
const LOW: Vec3 = Vec3::new(-0.95, 0.25, -2.2);
const HIGH: Vec3 = Vec3::new(0.95, 1.15, 2.2);

/// How far behind the body the light is measured, in metres, and what is left there of the
/// even and of the mirrored light: counted with 30,000 rays for each place, outside of the
/// engine.
const LEFT: [(f32, f32, f32); 6] = [
    (-0.3, 0.14, 0.01),
    (0.05, 0.54, 0.01),
    (0.3, 0.66, 0.02),
    (0.7, 0.81, 0.05),
    (1.1, 0.89, 0.23),
    (1.6, 0.95, 0.87),
];

/// How far the picture may be from what was counted. Named before the first picture.
const NEAR: f32 = 0.05;

fn polished(color: f32) -> Material {
    Material {
        base_color: Vec3::splat(color).extend(1.0),
        roughness: 0.3,
        metallic: 0.0,
        ..Default::default()
    }
}

/// Adds the box of the body, in the space of its entity, which stands on the road.
fn add_shade(scene: &mut TestScene) {
    let middle = Vec3::Y * (LOW.y + HIGH.y) / 2.0;
    let shade = BodyShade::new(middle, (HIGH - LOW) / 2.0);
    let body = scene.doc.spawn("Body");
    body.component("BodyShade", &shade).build();
}

/// A road of a colour, seen from behind the body. The body has its box if `shades`.
fn road(color: f32, with_body: bool, shades: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.9, 5.6), Vec3::new(0.0, 0.3, 1.0));
    let ground = Vec3::new(300.0, 2.0, 300.0);
    scene.cube(Vec3::NEG_Y, ground, polished(color));
    if with_body {
        scene.cube((LOW + HIGH) / 2.0, HIGH - LOW, polished(0.0));
    }
    if shades {
        add_shade(&mut scene);
    }
    // Without a sun, the engine adds one of its own.
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    scene
}

/// A renderer of a scene under an even sky of a brightness, without the effects that read the
/// picture.
fn under_sky(scene: &TestScene, sky: f32, config: &RenderConfig) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig {
        occlusion: Occlusion::None,
        reflections: Reflections::SkyOnly,
        ..config.clone()
    };
    config.debug.uniform_sky = Some(sky);
    let mut renderer = renderer(scene, &config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    Some(renderer)
}

/// The light of the picture of a scene under an even sky of a brightness.
fn picture(scene: &TestScene, sky: f32) -> Option<image::Rgba32FImage> {
    let mut renderer = under_sky(scene, sky, &RenderConfig::default())?;
    Some(renderer.render_hdr(4).expect("a frame should render"))
}

/// The light of the road at each place. A black road has only mirrored light.
fn light(color: f32, with_body: bool, config: &RenderConfig) -> Option<Vec<f32>> {
    let scene = road(color, with_body, with_body);
    let mut renderer = under_sky(&scene, 1.0, config)?;
    let picture = renderer.render_hdr(4).expect("a frame should render");
    let at = |behind: f32| {
        let (x, y) = scene.pixel(Vec3::new(0.0, 0.0, HIGH.z + behind), SIZE.0, SIZE.1);
        picture.get_pixel(x, y).0[1]
    };
    Some(LEFT.iter().map(|(behind, ..)| at(*behind)).collect())
}

/// Checks what the body leaves at each place of [`LEFT`] with the settings of `config`.
fn check_what_is_left(name: &str, config: &RenderConfig) {
    let Some(mirrored) = light(0.0, true, config) else {
        return;
    };
    let whole = light(0.3, true, config).expect("a GPU");
    let free_mirrored = light(0.0, false, config).expect("a GPU");
    let free_whole = light(0.3, false, config).expect("a GPU");
    let mut wrong = Vec::new();
    for (i, (behind, even_left, mirrored_left)) in LEFT.into_iter().enumerate() {
        let free_even = free_whole[i] - free_mirrored[i];
        assert!(free_even > 0.01 && free_mirrored[i] > 0.01, "a free road");
        let even = (whole[i] - mirrored[i]) / free_even;
        let mirror = mirrored[i] / free_mirrored[i];
        println!(
            "{name}, {behind:5} m: even {even:.3} of {even_left}, mirrored {mirror:.3} of \
             {mirrored_left}"
        );
        if (even - even_left).abs() > NEAR || (mirror - mirrored_left).abs() > NEAR {
            wrong.push(behind);
        }
    }
    assert!(
        wrong.is_empty(),
        "{name}: wrong at {wrong:?} m behind the body"
    );
}

#[test]
fn req_rnd_171_a_road_has_the_light_that_a_body_over_it_leaves() {
    check_what_is_left("default", &RenderConfig::default());
}

// Criterion 2 on a road with grain. Where a grain tilts away from the camera, the mirrored way
// goes into the road, which mirrors it up to the underside of the body.
#[test]
fn req_rnd_171_a_grain_that_tilts_away_does_not_mirror_the_sky_under_a_body() {
    // Green over the middle tilts the plane towards -Z, here by 20 degrees.
    let normals = split_texture("grain_away", [128, 171, 247, 255], [128, 171, 247, 255]);
    let shoot = |shades: bool| {
        let mut scene = TestScene::new(Vec3::new(0.0, 1.9, 5.6), Vec3::new(0.0, 0.3, 1.0));
        let road = polished(0.0).with_normal_texture(normals.clone());
        let plane = scene.doc.spawn_plane().scale(300.0, 1.0, 300.0);
        plane.material(road).build();
        scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
        if shades {
            add_shade(&mut scene);
        }
        picture(&scene, 1.0).map(|picture| (picture, scene))
    };
    let Some((with, scene)) = shoot(true) else {
        return;
    };
    let (without, _) = shoot(false).expect("a GPU");
    // Counted with 20,000 rays for each place. The tolerance was named before the first picture.
    for (behind, counted) in [(-0.3, 0.136), (0.05, 0.150), (0.3, 0.172)] {
        let (x, y) = scene.pixel(Vec3::new(0.0, 0.0, HIGH.z + behind), SIZE.0, SIZE.1);
        let left = with.get_pixel(x, y).0[1] / without.get_pixel(x, y).0[1];
        println!("grain, {behind:5} m: {left:.3} of {counted}");
        assert!((left - counted).abs() < 0.08, "{behind} m: {left}");
    }
}

// Criterion 3: the same on every level, also where objects are lit when they are drawn.
#[test]
fn req_rnd_171_a_body_leaves_the_same_light_on_every_level() {
    for (tier, surface) in [
        (QualityTier::Low, Surface::Forward),
        (QualityTier::Low, Surface::Deferred),
        (QualityTier::Medium, Surface::Deferred),
        (QualityTier::Ultra, Surface::Deferred),
    ] {
        let config = RenderConfig {
            sun_shadows: SunShadows::of(tier),
            lamp_shadows: LampShadows::of(tier),
            surface,
            ..Default::default()
        };
        check_what_is_left(&format!("{tier:?} {surface:?}"), &config);
    }
}

// Criterion 3: the light follows a body that moves in the same frame.
#[test]
fn req_rnd_171_the_shade_follows_a_body_that_moves() {
    let scene = road(0.3, false, true);
    let open = || under_sky(&scene, 1.0, &RenderConfig::default());
    let Some(mut moving) = open() else {
        return;
    };
    let to = |renderer: &mut HeadlessRenderer, z: f32| {
        let world = renderer.world_mut();
        let mut bodies = world.query::<(&mut Transform, &BodyShade)>();
        for (mut place, _) in bodies.iter_mut(world) {
            place.position.z = z;
        }
    };
    to(&mut moving, -4.0);
    let start = moving.render_hdr(4).expect("a frame should render");
    let mut last = start.clone();
    // 0.5 m a frame, which is 30 m/s at 60 frames a second.
    for step in 1..=8 {
        to(&mut moving, -4.0 + 0.5 * step as f32);
        last = moving.render_hdr(1).expect("a frame should render");
    }
    let mut at_rest = open().expect("a GPU");
    let rest = at_rest.render_hdr(4).expect("a frame should render");
    let furthest = |one: &image::Rgba32FImage, other: &image::Rgba32FImage| {
        let pairs = one.pixels().zip(other.pixels());
        pairs.fold(0.0_f32, |most, (a, b)| most.max((a.0[1] - b.0[1]).abs()))
    };
    assert!(furthest(&start, &rest) > 0.1, "the shade has moved");
    let off = furthest(&last, &rest);
    assert!(off < 1e-4, "off by {off} after the last step");
}

// Criterion 5: what is left of the light of the road goes up from the body to the open road
// without a step, and has all of its light beyond the reach of the box.
#[test]
fn req_rnd_171_the_shade_of_a_body_ends_without_a_border() {
    // Without the drawn body, so that the whole road is seen.
    let shaded = road(0.3, false, true);
    let Some(with) = picture(&shaded, 1.0) else {
        return;
    };
    let without = picture(&road(0.3, false, false), 1.0).expect("a GPU");
    let left = |x: u32, y: u32| with.get_pixel(x, y).0[1] / without.get_pixel(x, y).0[1];
    // Along the line across the road behind the body, from pixel to pixel.
    let (_, y) = shaded.pixel(Vec3::new(0.0, 0.0, HIGH.z + 0.3), SIZE.0, SIZE.1);
    let step = |x: u32| (left(x + 1, y) - left(x, y)).abs();
    let widest = (0..SIZE.0 - 1).map(step).fold(0.0, f32::max);
    assert!(widest < 0.02, "a step of {widest}");
    let (x, y) = shaded.pixel(Vec3::new(8.0, 0.0, -2.0), SIZE.0, SIZE.1);
    assert_eq!(left(x, y), 1.0, "out of reach");
}

// Criterion 5: a floor inside of the box keeps its light.
#[test]
fn req_rnd_171_what_lies_inside_of_the_box_keeps_its_light() {
    let with_floor = |shades: bool| {
        let mut scene = road(0.3, false, shades);
        let floor = Vec3::new(1.6, 0.04, 3.6);
        scene.cube(Vec3::new(0.0, 0.5, 0.0), floor, polished(0.3));
        let place = scene.pixel(Vec3::new(0.0, 0.52, 0.5), SIZE.0, SIZE.1);
        picture(&scene, 1.0).map(|picture| *picture.get_pixel(place.0, place.1))
    };
    let Some(shaded) = with_floor(true) else {
        return;
    };
    assert_eq!(Some(shaded), with_floor(false));
}

// Criterion 6: only the light of the sky is taken.
#[test]
fn req_rnd_171_the_light_of_the_sun_and_of_lamps_stays() {
    let lit = |shades: bool| {
        let mut scene = road(0.3, false, shades);
        scene.sun(DirectionalLight::new(Vec3::new(0.2, -1.0, 0.1), Vec3::ONE).with_intensity(3.0));
        let lamp = scene.doc.spawn("Lamp").position(1.0, 1.0, 2.0);
        lamp.component(
            "PointLight",
            &PointLight::new(Vec3::ONE, 8.0).with_intensity(5.0),
        )
        .build();
        picture(&scene, 0.0)
    };
    let Some(shaded) = lit(true) else {
        return;
    };
    let free = lit(false).expect("a GPU");
    assert!(
        free.pixels().any(|pixel| pixel.0[1] > 0.1),
        "the road is lit"
    );
    assert!(
        shaded == free,
        "a light other than that of the sky has changed"
    );
}
