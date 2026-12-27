//! A glowing surface gives a room the light that it sends out, whatever its size and shape
//! (REQ-RND-102).

use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{AmbientLight, IndirectLight, Material, ProbeVolume, RenderConfig};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

mod exact;

/// Where the glowing body is in the room, whose inside is 6 m wide, long and high.
const BODY: Vec3 = Vec3::new(0.0, 2.6, 0.0);
/// The light of each body in cd, as the mean over all directions.
const LIGHT: f32 = 10.0;
/// The part of the light that the walls give back.
const ALBEDO: f32 = 0.5;
/// Places on the floor and on two walls.
const PLACES: [Vec3; 4] = [
    Vec3::new(1.5, 0.0, 0.5),
    Vec3::new(-1.5, 0.0, -1.0),
    Vec3::new(3.0, 1.5, 0.0),
    Vec3::new(0.0, 3.0, -3.0),
];

/// A body that glows on all sides, as wide as it needs to give `LIGHT`.
fn glass(surface: f32) -> Material {
    Material {
        emissive: Vec3::ONE,
        emissive_intensity: 4.0 * LIGHT / surface,
        ..matte(0.0, 0.0, 0.0)
    }
}

fn wall() -> Material {
    Material {
        roughness: 1.0,
        ..matte(ALBEDO, ALBEDO, ALBEDO)
    }
}

/// The closed grey room without a lamp, seen from `eye` towards `target`.
fn room(eye: Vec3, target: Vec3) -> TestScene {
    let mut scene = TestScene::new(eye, target);
    scene.sun(sun_light().with_intensity(0.0));
    let grey = wall();
    for side in [Vec3::X, Vec3::Y, Vec3::Z] {
        for way in [-3.25, 3.25] {
            let size = Vec3::splat(7.0) - side * 6.5;
            scene.cube(Vec3::Y * 3.0 + side * way, size, grey.clone());
        }
    }
    scene
}

fn ball(scene: &mut TestScene, radius: f32) {
    let glass = glass(4.0 * std::f32::consts::PI * radius * radius);
    let ball = scene.doc.spawn_sphere().position_vec(BODY);
    let _ = ball.uniform_scale(2.0 * radius).material(glass).build();
}

fn slab(scene: &mut TestScene, size: Vec3) {
    let surface = 2.0 * (size.x * size.y + size.y * size.z + size.z * size.x);
    scene.cube(BODY, size, glass(surface));
}

/// A renderer that shows only the light of the body, once it was measured.
fn renderer(scene: &TestScene) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig {
        indirect_light: IndirectLight::Probes,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.0);
    let mut renderer = scene.renderer(&config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    renderer.measure_light().expect("the light is measured");
    Some(renderer)
}

/// The mean of a picture, from 0 to 255.
fn mean(renderer: &mut HeadlessRenderer) -> f32 {
    let image = renderer.render(1).expect("a frame should render");
    let sum: f32 = image.pixels().map(|pixel| f32::from(pixel.0[1])).sum();
    sum / (image.width() * image.height()) as f32
}

/// How bright the wall looks for each lux of light from all sides. It is more than a matt
/// surface of `ALBEDO` gives, since every surface also reflects a little like a mirror.
fn seen_for_a_lux() -> Option<f32> {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.2, 1.5), Vec3::ZERO);
    scene.sun(sun_light().with_intensity(0.0));
    scene.cube(Vec3::Y * -0.25, Vec3::new(7.0, 0.5, 7.0), wall());
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(1.0);
    let mut renderer = scene.renderer(&config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    let image = renderer.render_hdr(1).expect("a frame should render");
    let (x, y) = scene.pixel(Vec3::ZERO, WIDTH, HEIGHT);
    Some(image.get_pixel(x, y).0[1] / std::f32::consts::PI)
}

/// The light that arrives at each of `PLACES` in lux, as the mean of `frames` frames. The probes
/// around the place are `spacing` apart, if it says so.
fn light_at_places(
    add: &dyn Fn(&mut TestScene),
    frames: u32,
    spacing: Option<f32>,
) -> Option<[f32; 4]> {
    let per_lux = seen_for_a_lux()?;
    let mut light = [0.0; 4];
    for (place, light) in PLACES.into_iter().zip(&mut light) {
        // From the middle of the room, below the body.
        let mut scene = room(Vec3::new(0.2, 1.2, 0.2), place);
        add(&mut scene);
        if let Some(spacing) = spacing {
            let size = 8.0 * spacing;
            let volume = ProbeVolume::new(size, size, size).with_spacing(spacing);
            let around = scene.doc.spawn("Volume").position_vec(place);
            let _ = around.component("ProbeVolume", &volume).build();
        }
        let mut renderer = renderer(&scene)?;
        let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
        for _ in 0..frames {
            let image = renderer.render_hdr(1).expect("a frame should render");
            *light += image.get_pixel(x, y).0[1] / per_lux / frames as f32;
        }
    }
    Some(light)
}

// Criteria 1 and 2. The rays of a probe hit the smallest ball once in thousands of rounds.
#[test]
fn req_rnd_102_a_ball_lights_a_room_the_same_whatever_its_size() {
    let mut means = Vec::new();
    for radius in [0.02, 0.05, 0.1, 0.2, 0.4] {
        let mut scene = room(Vec3::new(-2.7, 3.3, 2.7), Vec3::new(1.0, 0.4, 0.0));
        ball(&mut scene, radius);
        let mut renderer = require_gpu!(renderer(&scene));
        let mut last = mean(&mut renderer);
        let mut step = 0.0_f32;
        for _ in 0..60 {
            let now = mean(&mut renderer);
            step = step.max((now - last).abs());
            last = now;
        }
        println!("ball of {radius} m: mean {last}, largest step {step}");
        assert!(step < 0.5, "a ball of {radius} m: a step of {step}");
        means.push(last);
    }
    let least = means.iter().copied().fold(f32::MAX, f32::min);
    let most = means.iter().copied().fold(0.0, f32::max);
    assert!(least > 20.0 && most / least < 1.05, "{means:?}");
}

// Criterion 7, for each body in a test of its own: they run side by side.
#[test]
fn req_rnd_102_a_ball_gives_the_light_that_it_sends_out() {
    assert_gives_its_light("ball", &|scene| ball(scene, 0.05), &exact::ball);
}

#[test]
fn req_rnd_102_a_tube_gives_the_light_that_it_sends_out() {
    let tube = Vec3::new(1.0, 0.04, 0.04);
    assert_gives_its_light("tube", &|scene| slab(scene, tube), &exact::slab(tube));
}

#[test]
fn req_rnd_102_a_panel_gives_the_light_that_it_sends_out() {
    let panel = Vec3::new(1.0, 0.02, 1.5);
    assert_gives_its_light("panel", &|scene| slab(scene, panel), &exact::slab(panel));
}

/// Fails unless the body that `add` puts into the room gives it the light that `body` computes.
fn assert_gives_its_light(
    name: &str,
    add: &dyn Fn(&mut TestScene),
    body: &dyn Fn((Vec3, Vec3)) -> f32,
) {
    let facing = [Vec3::Y, Vec3::Y, -Vec3::X, Vec3::Z];
    let spots = [0, 1, 2, 3].map(|i| (PLACES[i], facing[i]));
    let exact = exact::light(spots, body);
    let sum = |light: &[f32; 4]| light.iter().sum::<f32>();
    // A wall reads probes that stand in front of it, nearer to the body than it is. So it gets
    // a little more light, and less of that the closer together they are.
    for (spacing, most) in [(None, 0.12), (Some(0.25), 0.07)] {
        let found = require_gpu!(light_at_places(add, 20, spacing));
        let part = sum(&found) / sum(&exact);
        println!("{name}, {spacing:?}: {found:.2?}, exact {exact:.2?}, together {part:.3}");
        assert!((part - 1.0).abs() < most, "{name}, {spacing:?}: {part}");
    }
}
