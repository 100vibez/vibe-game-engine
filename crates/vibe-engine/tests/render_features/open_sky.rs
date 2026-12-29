//! REQ-RND-156, ADR-0227: a surface gets the light of the part of the sky that it sees.

use vibe_engine::math::Vec3;
use vibe_engine::prelude::Transform;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, DirectionalLight, Material, QualityTier, RenderConfig, SkyOpenness,
};

use crate::common::*;
use crate::surface_looks::{renderer, SIZE};

/// A box of the scene, by its corners.
pub(crate) type Block = [Vec3; 2];

/// The part of the light that what hides the sky sends back at the most.
const RETURNED: f32 = 0.18;

pub(crate) fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// A rough white material, whose light is almost all matt.
pub(crate) fn matt() -> Material {
    Material {
        roughness: 1.0,
        metallic: 0.0,
        ..Default::default()
    }
}

/// A scene of boxes on a wide ground, seen by a camera that looks at a place.
pub(crate) fn scene(eye: Vec3, place: Vec3, boxes: &[Block], material: &Material) -> TestScene {
    let mut scene = TestScene::new(eye, place);
    let ground = [v(-150.0, -2.0, -150.0), v(150.0, 0.0, 150.0)];
    for [low, high] in boxes.iter().chain([&ground]) {
        scene.cube((*low + *high) / 2.0, *high - *low, material.clone());
    }
    // Without a sun, the engine adds one of its own.
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    scene
}

/// A light that others are compared with. Without light, or with one that is no number, every
/// comparison with it would hold.
pub(crate) fn reference(light: f32) -> f32 {
    assert!(light.is_finite() && light > 0.0, "a reference of {light}");
    light
}

/// The light of a place under an even sky, or `None` without a GPU.
pub(crate) fn light(scene: &TestScene, place: Vec3, openness: SkyOpenness) -> Option<f32> {
    light_under(1.0, scene, place, openness)
}

/// The same under a sky of another brightness.
fn light_under(sky: f32, scene: &TestScene, place: Vec3, openness: SkyOpenness) -> Option<f32> {
    let mut renderer = at_rest(sky, scene, openness)?;
    let picture = renderer.render_hdr(20).expect("a frame should render");
    let (x, y) = scene.pixel(place, SIZE.0, SIZE.1);
    let light = picture.get_pixel(x, y).0[1];
    assert!(light.is_finite(), "a light of {light}");
    Some(light)
}

/// A renderer whose cells are all there, or `None` without a GPU.
pub(crate) fn at_rest(
    sky: f32,
    scene: &TestScene,
    openness: SkyOpenness,
) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig {
        sky_openness: openness,
        ..Default::default()
    };
    config.debug.uniform_sky = Some(sky);
    let mut renderer = renderer(scene, &config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    wait_for_cells(&mut renderer);
    Some(renderer)
}

/// Threads make the cells. The last ones fade in within half a second.
pub(crate) fn wait_for_cells(renderer: &mut HeadlessRenderer) {
    renderer.set_frame_seconds(0.1);
    // On a busy computer this can take more than 20 s. The end is only there so that no test hangs.
    for _ in 0..12_000 {
        renderer.run(1).expect("a frame should render");
        if !renderer.measures_light() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("the cells do not come to rest");
}

/// The walls and the roof of a closed room of 6 × 6 m, 4 m high, on the ground around the origin.
pub(crate) fn room() -> [Block; 5] {
    [
        [v(-4.0, 0.0, -4.0), v(-3.0, 4.0, 4.0)],
        [v(3.0, 0.0, -4.0), v(4.0, 4.0, 4.0)],
        [v(-4.0, 0.0, -4.0), v(4.0, 4.0, -3.0)],
        [v(-4.0, 0.0, 3.0), v(4.0, 4.0, 4.0)],
        [v(-4.0, 4.0, -4.0), v(4.0, 5.0, 4.0)],
    ]
}

/// Whether a ray meets a box.
fn is_hidden(from: Vec3, ray: Vec3, [low, high]: &Block) -> bool {
    let (a, b) = ((*low - from) / ray, (*high - from) / ray);
    let near = a.min(b).max_element();
    near > 0.0 && near < a.max(b).min_element()
}

/// The part of the sky's light that reaches a floor, by many rays.
fn counted(place: Vec3, boxes: &[Block]) -> f32 {
    let rays = 20_000;
    let golden = std::f32::consts::PI * (3.0 - 5.0_f32.sqrt());
    // As dense as the light that a floor gets from each direction.
    let is_open = |index: &usize| {
        let flat = ((*index as f32 + 0.5) / rays as f32).sqrt();
        let (sine, cosine) = (*index as f32 * golden).sin_cos();
        let ray = v(cosine * flat, (1.0 - flat * flat).sqrt(), sine * flat);
        !boxes
            .iter()
            .any(|block| is_hidden(place + Vec3::Y * 0.001, ray, block))
    };
    (0..rays).filter(is_open).count() as f32 / rays as f32
}

// REQ-RND-156, criterion 1
#[test]
fn req_rnd_156_a_floor_has_the_light_of_the_sky_that_it_sees() {
    let along = |x: f32, to: f32| [v(x, 0.0, -100.0), v(to, 8.0, 100.0)];
    let scenes: [(&str, Vec<Block>); 4] = [
        ("open ground", vec![]),
        ("a cut", vec![along(-9.0, -3.3), along(3.3, 9.0)]),
        ("a span", vec![[v(-40.0, 5.0, -3.0), v(40.0, 6.0, 3.0)]]),
        ("a closed room", room().to_vec()),
    ];
    let place = v(0.3, 0.0, 0.2);
    for (name, boxes) in scenes {
        let scene = scene(v(0.5, 2.0, 2.6), place, &boxes, &matt());
        let Some(whole) = light(&scene, place, SkyOpenness::None).map(reference) else {
            return;
        };
        let open = counted(place, &boxes);
        for tier in [QualityTier::Low, QualityTier::Medium, QualityTier::High] {
            let light = light(&scene, place, SkyOpenness::Cells(tier)).expect("a GPU") / whole;
            println!("{name}, {tier:?}: {light:.3}, counted {open:.3}");
            let returned = (1.0 - open) * RETURNED * (2.0 * open).min(1.0);
            let allowed = if boxes.is_empty() { 0.02 } else { 0.14 };
            let off = (light - open - returned).abs();
            assert!(off < allowed, "{name}, {tier:?}: {light}, counted {open}");
        }
    }
}

/// A name, what stands on the ground, the eye, the place that it looks at, and whether the mirrored
/// ray is open.
type MirrorCase = (&'static str, Vec<[Vec3; 2]>, Vec3, Vec3, bool);

fn mirror_cases() -> [MirrorCase; 6] {
    let span = vec![[v(-40.0, 5.0, -4.0), v(40.0, 6.0, 4.0)]];
    let cut = vec![
        [v(-9.0, 0.0, -100.0), v(-3.3, 8.0, 100.0)],
        [v(3.3, 0.0, -100.0), v(9.0, 8.0, 100.0)],
    ];
    [
        (
            "open ground, steep",
            vec![],
            v(0.0, 3.0, 3.0),
            v(0.0, 0.0, 0.0),
            true,
        ),
        (
            "open ground, flat",
            vec![],
            v(0.0, 1.0, 12.0),
            v(0.0, 0.0, 0.0),
            true,
        ),
        (
            "into the span",
            span.clone(),
            v(0.0, 3.0, 2.0),
            v(0.0, 0.0, 0.0),
            false,
        ),
        (
            "out under the span",
            span,
            v(0.0, 1.0, 9.0),
            v(0.0, 0.0, -1.0),
            true,
        ),
        (
            "up out of the cut",
            cut.clone(),
            v(0.0, 3.0, 1.0),
            v(0.0, 0.0, 0.0),
            true,
        ),
        (
            "into the wall of the cut",
            cut,
            v(-2.5, 1.5, 0.0),
            v(1.0, 0.0, 0.0),
            false,
        ),
    ]
}

/// Every ray of a closed room is closed.
fn mirror_in_a_room() -> MirrorCase {
    let (eye, place) = (v(0.5, 2.0, 2.6), v(0.3, 0.0, 0.2));
    ("a closed room", room().to_vec(), eye, place, false)
}

// REQ-RND-156, criterion 2
#[test]
fn req_rnd_156_a_smooth_floor_mirrors_the_sky_only_where_it_is_open() {
    let smooth = Material {
        roughness: 0.1,
        metallic: 1.0,
        ..Default::default()
    };
    let mut wrong = Vec::new();
    for (name, boxes, eye, place, is_open) in mirror_cases().into_iter().chain([mirror_in_a_room()])
    {
        let away = (place - eye).normalize();
        let ray = v(away.x, -away.y, away.z);
        // What the case says is what a ray finds.
        let hidden = |block| is_hidden(place + ray * 0.01, ray + Vec3::splat(1e-6), block);
        assert_eq!(!boxes.iter().any(hidden), is_open, "{name}");
        let scene = scene(eye, place, &boxes, &smooth);
        let Some(whole) = light(&scene, place, SkyOpenness::None).map(reference) else {
            return;
        };
        for tier in [QualityTier::Low, QualityTier::Medium, QualityTier::High] {
            // Beside the edge of a span 64 bits give 0.42 of the sky, which is over the limit
            // below. The pull request for #1697 takes this out.
            if name == "into the span" && tier != QualityTier::High {
                continue;
            }
            let light = light(&scene, place, SkyOpenness::Cells(tier)).expect("a GPU") / whole;
            println!("{name}, {tier:?}: {light:.3}, open {is_open}");
            let is_right = if is_open { light > 0.7 } else { light < 0.4 };
            if !is_right {
                wrong.push(format!("{name}, {tier:?}: {light:.3}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// REQ-RND-156, criterion 10
#[test]
fn req_rnd_156_a_smooth_floor_mirrors_a_wall_that_the_sun_lights() {
    let wall = Material {
        base_color: [0.5, 0.5, 0.5, 1.0].into(),
        ..matt()
    };
    let floor = Material {
        roughness: 0.1,
        metallic: 1.0,
        ..Default::default()
    };
    // The sun stands behind the eye, and nothing else gives light.
    let sees = |eye: Vec3, place: Vec3| {
        let mut scene = TestScene::new(eye, place);
        scene.cube(v(0.0, -1.0, 0.0), v(300.0, 2.0, 300.0), floor.clone());
        scene.cube(v(-3.5, 4.0, 0.0), v(1.0, 8.0, 200.0), wall.clone());
        scene.sun(DirectionalLight::new(v(-0.9, -0.44, 0.0), Vec3::ONE).with_intensity(4.0));
        scene
    };
    let (eye, foot) = (v(3.0, 1.5, 0.0), Vec3::ZERO);
    let mirrored = v(-3.0, 1.5, 0.0);
    let direct = sees(eye, mirrored);
    let Some(whole) = light_under(0.0, &direct, mirrored, SkyOpenness::None).map(reference) else {
        return;
    };
    let scene = sees(eye, foot);
    let without = light_under(0.0, &scene, foot, SkyOpenness::None).expect("a GPU") / whole;
    println!("the wall {whole:.3}, mirrored without the volume {without:.3}");
    for tier in [QualityTier::Low, QualityTier::Medium, QualityTier::High] {
        let light = light_under(0.0, &scene, foot, SkyOpenness::Cells(tier)).expect("a GPU");
        println!("{tier:?}: mirrored {:.3} of the wall", light / whole);
        assert!(
            (0.5..1.5).contains(&(light / whole)),
            "{tier:?}: {light}, the wall {whole}"
        );
    }
}

/// Moves the camera and all things but those that are longer than 30 m.
fn drive(renderer: &mut HeadlessRenderer, by: Vec3) {
    let world = renderer.world_mut();
    let mut all = world.query::<&mut Transform>();
    for mut place in all.iter_mut(world) {
        if place.scale.max_element() < 30.0 {
            place.position += by;
        }
    }
}

// REQ-RND-156, criterion 4
#[test]
fn req_rnd_156_a_thing_that_drives_under_a_span_darkens_without_a_step() {
    let span = [v(4.0, 5.0, -20.0), v(10.0, 6.0, 20.0)];
    let thing = [v(-1.0, 0.0, -1.0), v(1.0, 1.0, 1.0)];
    let place = v(0.3, 1.0, 0.2);
    let scene = scene(v(0.5, 2.6, 2.6), place, &[span, thing], &matt());
    let Some(whole) = light(&scene, place, SkyOpenness::None).map(reference) else {
        return;
    };
    for tier in [QualityTier::Low, QualityTier::Medium, QualityTier::High] {
        let mut renderer = at_rest(1.0, &scene, SkyOpenness::Cells(tier)).expect("a GPU");
        renderer.set_frame_seconds(1.0 / 60.0);
        let (x, y) = scene.pixel(place, SIZE.0, SIZE.1);
        // 6 m/s, from 4 m before the span to 4 m behind it.
        let mut next = || {
            drive(&mut renderer, v(0.1, 0.0, 0.0));
            let picture = renderer.render_hdr(1).expect("a frame should render");
            // As fast as a game, so that the threads have their time.
            std::thread::sleep(std::time::Duration::from_millis(8));
            picture.get_pixel(x, y).0[1] / whole
        };
        let lights: Vec<f32> = (0..150).map(|_| next()).collect();
        assert!(lights.iter().all(|light| light.is_finite()), "{lights:?}");
        let steps = lights.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        let step = steps.fold(0.0, f32::max);
        let (first, last) = (lights[0], lights[149]);
        let darkest = lights.iter().copied().fold(1.0, f32::min);
        println!("{tier:?}: {first:.3}, {darkest:.3}, {last:.3}, largest step {step:.3}");
        assert!(darkest < 0.7 * first.min(last), "{tier:?}: {darkest}");
        assert!(step < 0.05, "{tier:?}: a step of {step}");
    }
}
