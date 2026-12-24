//! The light of lamps and the shadows of the sun in the fog (REQ-RND-094, ADR-0174).
//!
//! The scenes are black, so the picture before tone mapping holds only the light of the air.

use crate::common::*;
use image::Rgba32FImage;
use vibe_engine::core::Transform;
use vibe_engine::ecs::{Entity, World};
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{
    AmbientLight, CameraExposure, DirectionalLight, LampShadows, LevelWater, LitAir, Material,
    Mesh, PointLight, QualityTier, RenderConfig, Sprite, SunShadows, TextInWorld, TextLook,
};

const RANGE: f32 = 40.0;
const DENSITY: f32 = 0.02;
/// The black wall behind all scenes, from the camera at the origin towards -Z.
const WALL: f32 = -20.0;

fn configuration(lit_air: LitAir) -> RenderConfig {
    let mut config = RenderConfig {
        lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
        sun_shadows: SunShadows::of(QualityTier::High),
        lit_air,
        ..screen_effects(false)
    };
    config.debug.uniform_sky = Some(0.0);
    config
}

fn black() -> Material {
    let mut paint = matte(0.0, 0.0, 0.0);
    paint.roughness = 1.0;
    paint
}

fn haze() -> FogSettings {
    FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        color: [1.0, 1.0, 1.0],
        density: DENSITY,
        height_falloff: 0.0,
        anisotropy: 0.3,
        ..FogSettings::default()
    }
}

fn slab(world: &mut World, place: Vec3, size: Vec3, paint: Material) -> Entity {
    let place = Transform::from_position(place).with_scale(size);
    world.spawn((place, Mesh::cube(), paint))
}

fn scene() -> TestScene {
    let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
    scene.exposed(0.0);
    scene
}

/// The black wall in haze, without any light.
fn stage(lit_air: LitAir) -> Option<HeadlessRenderer> {
    under_sun(lit_air, 0.0)
}

/// The same under a sun at the zenith. A scene without a sun would get one.
fn under_sun(lit_air: LitAir, sun: f32) -> Option<HeadlessRenderer> {
    let mut renderer = scene().renderer(&configuration(lit_air))?;
    let world = renderer.world_mut();
    world.insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    world.spawn((haze(),));
    let light = DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(sun);
    world.spawn((light.with_shadows(true),));
    let wall = Vec3::new(0.0, 0.0, WALL - 0.5);
    slab(world, wall, Vec3::new(80.0, 80.0, 1.0), black());
    Some(renderer)
}

fn bulb(intensity: f32) -> PointLight {
    PointLight::new(Vec3::ONE, RANGE)
        .with_intensity(intensity)
        .with_radius(0.05)
        .with_shadows(false)
}

fn add_bulb(renderer: &mut HeadlessRenderer, place: Vec3, light: PointLight) -> Entity {
    let world = renderer.world_mut();
    world.spawn((Transform::from_position(place), light))
}

fn picture(renderer: &mut HeadlessRenderer) -> Rgba32FImage {
    renderer.render_hdr(1).expect("a frame should render")
}

/// The light at the pixel of a place.
fn at(light: &Rgba32FImage, place: Vec3) -> f32 {
    let (x, y) = scene().pixel(place, WIDTH, HEIGHT);
    light.get_pixel(x, y).0[0]
}

/// The place on the wall that the middle of the pixel of `place` shows.
fn middle_of_pixel(place: Vec3) -> Vec3 {
    let (x, y) = scene().pixel(place, WIDTH, HEIGHT);
    // The view is 60 degrees high.
    let unit = -WALL * 30.0_f32.to_radians().tan() / (HEIGHT as f32 * 0.5);
    let across = x as f32 + 0.5 - WIDTH as f32 * 0.5;
    let up = HEIGHT as f32 * 0.5 - (y as f32 + 0.5);
    Vec3::new(across * unit, up * unit, WALL)
}

/// The largest difference between two pictures.
fn largest(a: &Rgba32FImage, b: &Rgba32FImage) -> f32 {
    let pairs = a.pixels().zip(b.pixels());
    pairs.fold(0.0, |most, (a, b)| most.max((a.0[0] - b.0[0]).abs()))
}

fn brightest(light: &Rgba32FImage) -> f32 {
    light.pixels().fold(0.0, |most, p| most.max(p.0[0]))
}

/// The light that the haze sends to the eye from a bulb without shadows, on the way to `end`,
/// added up in steps of a millimetre: the fog weakens it from the bulb to each place and on.
fn reference(lamp: Vec3, intensity: f32, end: Vec3) -> f32 {
    let (direction, length) = (end.normalize(), end.length());
    let step = 1e-3;
    let g = haze().anisotropy;
    let sum: f64 = (0..(length / step) as u32)
        .map(|i| {
            let distance = (i as f32 + 0.5) * step;
            let way = direction * distance - lamp;
            let r = way.length();
            let cosine = -direction.dot(way) / r;
            let d = 1.0 + g * g - 2.0 * g * cosine;
            let phase = (1.0 - g * g) / (4.0 * std::f32::consts::PI * d * d.sqrt());
            let window = (1.0 - (r / RANGE).powi(2)).max(0.0).powi(2);
            let fog = (-DENSITY * (distance + r)).exp();
            f64::from(phase * window * fog / (r * r + 0.05 * 0.05) * step)
        })
        .sum();
    sum as f32 * DENSITY * intensity * CameraExposure::new(0.0).exposure()
}

/// Criterion 1: near and far from the lamp, before and behind it.
#[test]
fn req_rnd_094_the_haze_around_a_lamp_has_the_light_of_the_integral() {
    let mut renderer = require_gpu!(stage(LitAir::Volume));
    let lamp = Vec3::new(0.0, 0.5, -8.0);
    add_bulb(&mut renderer, lamp, bulb(100.0));
    let light = picture(&mut renderer);
    let mut missed = Vec::new();
    for aside in [0.15, 0.3, 0.6, 1.0, 2.0, 4.0, 8.0] {
        for up in [-0.4, 0.0, 0.4] {
            let place = middle_of_pixel(Vec3::new(aside * 2.0, up + 1.25, WALL));
            let (seen, right) = (at(&light, place), reference(lamp, 100.0, place));
            println!("{aside} {up}: {seen} against {right}, {:.3}", seen / right);
            if (seen / right - 1.0).abs() > 0.02 {
                missed.push((aside, up, seen / right));
            }
        }
    }
    assert!(missed.is_empty(), "{missed:?}");
}

/// Criterion 2: a lid over the lamp keeps its light from the air above.
#[test]
fn req_rnd_094_no_light_leaks_through_a_shade() {
    let lamp = Vec3::new(0.0, 0.0, -10.0);
    let shoot = |shade: bool| {
        let mut renderer = stage(LitAir::Volume)?;
        add_bulb(&mut renderer, lamp, bulb(100.0).with_shadows(true));
        if shade {
            let world = renderer.world_mut();
            slab(
                world,
                lamp + Vec3::Y * 0.2,
                Vec3::new(4.0, 0.04, 4.0),
                black(),
            );
            for side in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                let size = Vec3::new(4.0, 0.5, 4.0) - side.abs() * 3.96;
                slab(world, lamp + side * 2.0 - Vec3::Y * 0.05, size, black());
            }
        }
        Some(picture(&mut renderer))
    };
    let (open, shaded) = (require_gpu!(shoot(false)), require_gpu!(shoot(true)));
    // The rim of the lid is below the lamp, so no light gets to these rays past it.
    for up in [0.6, 1.0, 1.6] {
        let place = lamp + Vec3::Y * up;
        let leak = at(&shaded, place) / at(&open, place);
        println!("{up} m above the lamp: {leak}");
        assert!(
            leak < 0.01,
            "{up} m above the lamp {leak} of its light leaks"
        );
    }
    let below = lamp - Vec3::Y * 0.8;
    let kept = at(&shaded, below) / at(&open, below);
    assert!(kept > 0.5, "below the lid the air is lit: {kept}");
}

/// Criterion 3: nothing is kept from the frame before.
#[test]
fn req_rnd_094_a_lamp_that_goes_off_is_dark_in_the_same_frame() {
    let mut renderer = require_gpu!(stage(LitAir::Volume));
    let lamp = add_bulb(&mut renderer, Vec3::new(1.0, 0.5, -8.0), bulb(100.0));
    let lit = picture(&mut renderer);
    assert!(brightest(&lit) > 0.1, "{}", brightest(&lit));
    renderer.world_mut().despawn(lamp);
    assert_eq!(brightest(&picture(&mut renderer)), 0.0);
    // And a lamp that comes on is all there in its first frame.
    add_bulb(&mut renderer, Vec3::new(1.0, 0.5, -8.0), bulb(100.0));
    assert_eq!(largest(&picture(&mut renderer), &lit), 0.0);
}

/// Criterion 4: seventeen lamps for sixteen patches. One of them grows from less to more than
/// the others, so a patch moves to it.
#[test]
fn req_rnd_094_a_lamp_that_gains_a_patch_does_not_pop() {
    let mut renderer = require_gpu!(stage(LitAir::Volume));
    for i in 0..16 {
        let place = Vec3::new((i % 4) as f32 * 1.6 - 2.4, (i / 4) as f32 - 1.5, -8.0);
        add_bulb(&mut renderer, place, bulb(100.0 + i as f32));
    }
    let grows = add_bulb(&mut renderer, Vec3::new(3.6, 0.0, -8.0), bulb(80.0));
    // The share of the patch grows from 0 to 1 between 100 and 125 cd.
    let mut before: Option<Rgba32FImage> = None;
    let mut most: f32 = 0.0;
    for step in 0..=70 {
        let now = bulb(95.0 + 0.5 * step as f32);
        *renderer
            .world_mut()
            .get_mut::<PointLight>(grows)
            .expect("the lamp") = now;
        let light = picture(&mut renderer);
        if let Some(before) = &before {
            most = most.max(largest(&light, before) / brightest(&light));
        }
        before = Some(light);
    }
    println!("largest change in a step of 0.5 %: {most} of the brightest place");
    assert!(most < 0.03, "a step changes the picture by {most}");
}

/// Where the things of criterion 5 stand.
const STAND: Vec3 = Vec3::new(0.0, 0.0, -9.0);

/// The light in the air before what `put` places at [`STAND`], at three places across it: the
/// difference that the setting makes.
fn air_before(put: &dyn Fn(&mut World)) -> Option<[f32; 3]> {
    let [with, without] = [LitAir::Volume, LitAir::None].map(|lit| {
        let mut renderer = stage(lit)?;
        add_bulb(&mut renderer, Vec3::new(0.3, 0.4, -8.8), bulb(100.0));
        put(renderer.world_mut());
        Some(picture(&mut renderer))
    });
    let (with, without) = (with?, without?);
    Some([0.0, 0.2, 0.5].map(|x| {
        let place = STAND + Vec3::X * x;
        at(&with, place) - at(&without, place)
    }))
}

/// A black pane at [`STAND`]: a wall with an `alpha` of 1.
fn pane(world: &mut World, alpha: f32) {
    let mut paint = black();
    paint.base_color = Vec4::new(0.0, 0.0, 0.0, alpha);
    let middle = STAND - Vec3::Z * 0.01;
    slab(world, middle, Vec3::new(4.0, 4.0, 0.02), paint);
}

fn assert_same_air(what: &str, seen: [f32; 3], wall: [f32; 3], allowed: f32) {
    println!("{what} {seen:?}, wall {wall:?}");
    for (seen, wall) in seen.into_iter().zip(wall) {
        assert!(wall > 0.05, "there is light before the wall");
        assert!(
            (seen / wall - 1.0).abs() < allowed,
            "{what}: {seen}, {wall}"
        );
    }
}

/// Criterion 5: what stands at one place is seen through the same air.
#[test]
fn req_rnd_094_glass_and_sprites_have_the_air_of_a_wall() {
    let wall = require_gpu!(air_before(&|world| pane(world, 1.0)));
    let glass = air_before(&|world| pane(world, 0.99)).expect("the same GPU");
    let sprite = air_before(&|world| {
        let sprite = Sprite {
            color: [0.0, 0.0, 0.0, 1.0],
            ..Default::default()
        };
        let place = Transform::from_position(STAND).with_scale(Vec3::splat(400.0));
        world.spawn((place, sprite));
    });
    // A hundredth of the light behind the glass comes through it.
    assert_same_air("glass", glass, wall, 0.03);
    assert_same_air("sprite", sprite.expect("the same GPU"), wall, 0.01);
}

/// Criterion 5, for the bar of a large H: a text that the scene lights, and one that shines.
#[test]
fn req_rnd_094_texts_have_the_air_of_a_wall() {
    let wall = require_gpu!(air_before(&|world| pane(world, 1.0)));
    for shines in [false, true] {
        let text = air_before(&|world| {
            let look = TextLook::new(10.0).with_color(Vec4::new(0.0, 0.0, 0.0, 1.0));
            let text = TextInWorld::new("H").with_look(look);
            let text = if shines { text.shining(1.0) } else { text };
            world.spawn((Transform::from_position(STAND), text));
        });
        assert_same_air("text", text.expect("the same GPU"), wall, 0.01);
    }
}

/// Criterion 5, for level water: it has the air of an ordinary floor.
#[test]
fn req_rnd_094_level_water_has_the_air_of_a_floor() {
    let look = Vec3::new(0.0, -1.0, -5.0);
    let air = |water: bool| {
        let [with, without] = [LitAir::Volume, LitAir::None].map(|lit| {
            let mut renderer = stage(lit)?;
            add_bulb(&mut renderer, Vec3::new(0.4, -0.5, -4.0), bulb(20.0));
            let world = renderer.world_mut();
            let place = Transform::from_position(Vec3::new(0.0, -1.0, -8.0))
                .with_scale(Vec3::new(16.0, 1.0, 14.0));
            let floor = world.spawn((place, Mesh::plane(), black()));
            if water {
                world.insert(floor, LevelWater { ripples: 0.0 });
            }
            Some(picture(&mut renderer))
        });
        Some(at(&with?, look) - at(&without?, look))
    };
    let (floor, water) = (require_gpu!(air(false)), require_gpu!(air(true)));
    println!("floor {floor}, water {water}");
    assert!(floor > 0.01 && (water / floor - 1.0).abs() < 0.03);
}

/// Criterion 6: the camera beside a lamp, inside it and at its middle.
#[test]
fn req_rnd_094_the_light_is_finite_inside_a_lamp() {
    for distance in [0.0, 0.004, 0.02, 0.1, 0.5] {
        let mut renderer = require_gpu!(stage(LitAir::Volume));
        let place = Vec3::NEG_Z * distance;
        add_bulb(&mut renderer, place, bulb(1.0).with_radius(0.1));
        let light = picture(&mut renderer);
        let good = |p: &image::Rgba<f32>| p.0.iter().all(|v| v.is_finite() && *v >= 0.0);
        assert!(light.pixels().all(good), "at {distance} m");
        // The sum of 1 / r^2 on a way through a ball of 0.1 m is at most pi / 0.1, and half of
        // it from its middle on. The haze turns at most 0.21 of the light into a direction.
        let most = 0.21 * DENSITY * std::f32::consts::PI / 0.1;
        println!("{distance} m: {} of at most {most}", brightest(&light));
        assert!(brightest(&light) < most, "at {distance} m");
    }
}

/// Criterion 7: the light of lamps adds up, also where their patches lie over each other in the
/// picture or next to each other in the texture. So no part of the texture reads another.
#[test]
fn req_rnd_094_the_light_of_lamps_adds_up() {
    let places = [
        Vec3::new(0.0, 0.0, -6.0),
        Vec3::new(0.2, 0.1, -9.0),
        Vec3::new(3.0, -1.0, -7.0),
        Vec3::new(-3.0, 1.0, -7.0),
    ];
    let shoot = |lamps: &[Vec3]| {
        let mut renderer = stage(LitAir::Volume)?;
        for place in lamps {
            add_bulb(&mut renderer, *place, bulb(20.0));
        }
        Some(picture(&mut renderer))
    };
    let mut sum = require_gpu!(shoot(&places[..1]));
    for place in &places[1..] {
        let one = shoot(&[*place]).expect("the same GPU");
        for (sum, one) in sum.pixels_mut().zip(one.pixels()) {
            sum.0[0] += one.0[0];
        }
    }
    let all = shoot(&places).expect("the same GPU");
    let difference = largest(&all, &sum) / brightest(&all);
    println!("together and one by one differ by {difference} of the brightest place");
    assert!(difference < 0.005, "{difference}");
}

/// Criterion 8: a roof keeps the sun from the fog under it, and only there.
#[test]
fn req_rnd_094_the_fog_under_a_roof_has_no_sun() {
    let shoot = |lit: LitAir, roof: bool| {
        let mut renderer = under_sun(lit, 20.0)?;
        let world = renderer.world_mut();
        if roof {
            let size = Vec3::new(80.0, 0.5, 80.0);
            slab(world, Vec3::Y * 12.0, size, black());
        }
        Some(at(&picture(&mut renderer), Vec3::new(0.0, 0.0, WALL)))
    };
    let open = require_gpu!(shoot(LitAir::None, false));
    let lit_open = shoot(LitAir::Volume, false).expect("the same GPU");
    let roofed = shoot(LitAir::Volume, true).expect("the same GPU");
    println!("open {open} and {lit_open}, under the roof {roofed}");
    assert!((lit_open / open - 1.0).abs() < 0.01);
    assert!(roofed.abs() < 0.03 * open, "{roofed} of {open}");
}

/// The passes of a frame, by name.
fn passes(renderer: &mut HeadlessRenderer) -> Vec<String> {
    renderer.set_measuring(true);
    for _ in 0..6 {
        renderer.run(1).expect("a frame should render");
        if let Some(times) = renderer.frame_times() {
            return times.passes.iter().map(|p| p.name.clone()).collect();
        }
    }
    panic!("no times arrived");
}

/// Criterion 9: off, there is no pass; and it is off unless a game asks for it.
#[test]
fn req_rnd_094_off_has_no_pass() {
    assert_eq!(RenderConfig::default().lit_air, LitAir::None);
    for (lit, there) in [(LitAir::None, false), (LitAir::Volume, true)] {
        let mut renderer = require_gpu!(stage(lit));
        add_bulb(&mut renderer, Vec3::new(0.0, 0.0, -8.0), bulb(10.0));
        let names = passes(&mut renderer);
        assert_eq!(names.iter().any(|n| n == "lit_air"), there, "{names:?}");
    }
}

/// Criterion 8: where the shadows take all of the sun from the fog, no more than all is taken.
/// The view looks into a low sun behind the wall, where the phase function has its peak.
#[test]
fn req_rnd_094_the_fog_in_a_shadow_is_never_darker_than_black() {
    for (elevation, aside) in [(2.0_f32, 0.0_f32), (8.0, 0.03), (8.0, 0.3), (15.0, 0.2)] {
        let mut renderer = require_gpu!(scene().renderer(&configuration(LitAir::Volume)));
        let world = renderer.world_mut();
        world.insert_resource(AmbientLight {
            color: Vec3::ZERO,
            intensity: 0.0,
        });
        world.spawn((FogSettings {
            anisotropy: 0.8,
            ..haze()
        },));
        let high = elevation.to_radians().tan();
        let sun = DirectionalLight::new(-Vec3::new(aside, high, -1.0).normalize(), Vec3::ONE);
        world.spawn((sun.with_intensity(20.0).with_shadows(true),));
        let wall = Vec3::new(0.0, 0.0, WALL - 0.5);
        slab(world, wall, Vec3::new(80.0, 80.0, 1.0), black());
        let light = picture(&mut renderer);
        let least = light.pixels().fold(f32::MAX, |least, p| least.min(p.0[0]));
        renderer.set_config(configuration(LitAir::None));
        let open = brightest(&picture(&mut renderer));
        let left = brightest(&light) / open;
        println!("sun at {elevation} deg, {aside}: least {least}, {left} of the open fog is left");
        assert!(least >= 0.0, "{least} with the sun at {elevation} degrees");
        assert!(left < 0.01, "{left} with the sun at {elevation} degrees");
    }
}
