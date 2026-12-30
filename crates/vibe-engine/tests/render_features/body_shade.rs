//! REQ-RND-171: a body takes the even and the mirrored light of the sky from the road under
//! and behind it, also where no camera sees its underside (#1744).

use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    AmbientLight, BodyShade, DirectionalLight, Material, Occlusion, PointLight, Reflections,
    RenderConfig,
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

/// A road of a colour, seen from behind the body. The body has its box if `shades`.
fn road(color: f32, with_body: bool, shades: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.9, 5.6), Vec3::new(0.0, 0.3, 1.0));
    let ground = Vec3::new(300.0, 2.0, 300.0);
    scene.cube(Vec3::NEG_Y, ground, polished(color));
    if with_body {
        scene.cube((LOW + HIGH) / 2.0, HIGH - LOW, polished(0.0));
    }
    if shades {
        // The box is given in the space of its entity, which stands on the road.
        let middle = Vec3::Y * (LOW.y + HIGH.y) / 2.0;
        let shade = BodyShade::new(middle, (HIGH - LOW) / 2.0);
        let body = scene.doc.spawn("Body");
        body.component("BodyShade", &shade).build();
    }
    // Without a sun, the engine adds one of its own.
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    scene
}

/// The light of the picture of a scene under an even sky of a brightness, without the effects
/// that read the picture.
fn picture(scene: &TestScene, sky: f32) -> Option<image::Rgba32FImage> {
    let mut config = RenderConfig {
        occlusion: Occlusion::None,
        reflections: Reflections::SkyOnly,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(sky);
    let mut renderer = renderer(scene, &config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    Some(renderer.render_hdr(4).expect("a frame should render"))
}

/// The light of the road at each place. A black road has only mirrored light.
fn light(color: f32, with_body: bool) -> Option<Vec<f32>> {
    let scene = road(color, with_body, with_body);
    let picture = picture(&scene, 1.0)?;
    let at = |behind: f32| {
        let (x, y) = scene.pixel(Vec3::new(0.0, 0.0, HIGH.z + behind), SIZE.0, SIZE.1);
        picture.get_pixel(x, y).0[1]
    };
    Some(LEFT.iter().map(|(behind, ..)| at(*behind)).collect())
}

#[test]
fn req_rnd_171_a_road_has_the_light_that_a_body_over_it_leaves() {
    let Some(mirrored) = light(0.0, true) else {
        return;
    };
    let whole = light(0.3, true).expect("a GPU");
    let free_mirrored = light(0.0, false).expect("a GPU");
    let free_whole = light(0.3, false).expect("a GPU");
    let mut wrong = Vec::new();
    for (i, (behind, even_left, mirrored_left)) in LEFT.into_iter().enumerate() {
        let free_even = free_whole[i] - free_mirrored[i];
        assert!(free_even > 0.01 && free_mirrored[i] > 0.01, "a free road");
        let even = (whole[i] - mirrored[i]) / free_even;
        let mirror = mirrored[i] / free_mirrored[i];
        println!(
            "{behind:5} m: even {even:.3} of {even_left}, mirrored {mirror:.3} of {mirrored_left}"
        );
        if (even - even_left).abs() > NEAR || (mirror - mirrored_left).abs() > NEAR {
            wrong.push(behind);
        }
    }
    assert!(wrong.is_empty(), "wrong at {wrong:?} m behind the body");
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
