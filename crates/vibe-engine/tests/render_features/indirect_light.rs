//! Light from the sky as far as it reaches a place, and light that bounces.

use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, DirectionalLight, IndirectLight, Material, QualityTier, Reflections, RenderConfig,
};

use crate::common::*;

/// Frames in which each probe measures several times. More would be more exact, and take
/// minutes on the software driver of CI.
pub(crate) const SETTLED: u32 = 24;

/// A renderer whose only light from above is a sky that is the same everywhere.
pub(crate) fn renderer(scene: &TestScene, indirect: bool, sky: f32) -> Option<HeadlessRenderer> {
    renderer_with(scene, indirect, sky, false)
}

/// The same, with or without reflections of what is on the screen.
fn renderer_with(
    scene: &TestScene,
    indirect: bool,
    sky: f32,
    reflections: bool,
) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig::default();
    if indirect {
        config.indirect_light = IndirectLight::Probes;
    }
    cast_shadows(&mut config);
    if reflections {
        config.reflections = Reflections::ScreenSpace(QualityTier::Medium.ssr_settings());
    }
    config.debug.uniform_sky = Some(sky);
    let mut renderer = scene.renderer(&config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    show_bounced_light_at_once(&mut renderer);
    Some(renderer)
}

/// Light from a place, after a number of frames.
fn light(scene: &TestScene, renderer: &mut HeadlessRenderer, frames: u32, place: Vec3) -> Vec3 {
    renderer.run(frames).expect("frames should render");
    let image = renderer.render_hdr(1).expect("a frame should render");
    let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
    let pixel = image.get_pixel(x, y).0;
    Vec3::new(pixel[0], pixel[1], pixel[2])
}

/// Walls, a floor and a ceiling around the origin. The camera is inside. With an opening,
/// one wall is left out.
pub(crate) fn room(wall: &Material, opening: bool) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.5, 2.5), Vec3::new(0.0, 0.5, -1.0));
    scene.sun(sun_light().with_intensity(0.0));
    let thick = 0.5;
    for (place, size) in [
        (Vec3::new(0.0, -0.25, 0.0), Vec3::new(7.0, thick, 7.0)),
        (Vec3::new(0.0, 3.25, 0.0), Vec3::new(7.0, thick, 7.0)),
        (Vec3::new(-3.25, 1.5, 0.0), Vec3::new(thick, 4.0, 7.0)),
        (Vec3::new(0.0, 1.5, -3.25), Vec3::new(7.0, 4.0, thick)),
        (Vec3::new(0.0, 1.5, 3.25), Vec3::new(7.0, 4.0, thick)),
        (Vec3::new(3.25, 1.5, 0.0), Vec3::new(thick, 4.0, 7.0)),
    ]
    .into_iter()
    .take(if opening { 5 } else { 6 })
    {
        scene.cube(place, size, wall.clone());
    }
    scene
}

pub(crate) const FLOOR: Vec3 = Vec3::new(0.0, 0.0, 0.0);

// REQ-RND-020
#[test]
fn the_sky_does_not_light_a_closed_room() {
    let closed = room(&matte(0.7, 0.7, 0.7), false);
    let mut without = require_gpu!(renderer(&closed, false, 1.0));
    let leak = light(&closed, &mut without, 1, FLOOR).x;
    assert!(
        leak > 0.3,
        "without indirect light, the sky is everywhere: {leak}"
    );

    let mut with = renderer(&closed, true, 1.0).expect("there is a GPU");
    let dark = light(&closed, &mut with, SETTLED, FLOOR).x;
    assert!(dark < 0.02, "{dark} of the sky comes through the walls");

    let open = room(&matte(0.7, 0.7, 0.7), true);
    let mut with = renderer(&open, true, 1.0).expect("there is a GPU");
    let lit = light(&open, &mut with, SETTLED, FLOOR).x;
    assert!((0.05..0.6).contains(&lit), "an opening lets {lit} in");
}

// REQ-RND-020
#[test]
fn an_open_place_gets_the_whole_sky() {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 3.0, 6.0), Vec3::ZERO);
    scene.sun(sun_light().with_intensity(0.0));
    let mut without = require_gpu!(renderer(&scene, false, 1.0));
    let mut with = renderer(&scene, true, 1.0).expect("there is a GPU");
    let expected = light(&scene, &mut without, 1, FLOOR).x;
    let found = light(&scene, &mut with, SETTLED, FLOOR).x;
    assert!(
        (found - expected).abs() < 0.03 * expected,
        "{found}, not {expected}"
    );
}

// REQ-RND-020
#[test]
fn light_bounces_and_takes_the_colour_of_what_it_touches() {
    // The sun shines on a red wall. The white floor next to it has no other light.
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 3.0, 8.0), Vec3::ZERO);
    let wall = Vec3::new(-2.5, 1.5, 0.0);
    scene.cube(wall, Vec3::new(1.0, 3.0, 4.0), matte(0.9, 0.05, 0.05));
    let towards = Vec3::new(-1.0, -0.02, 0.0).normalize();
    let sun = DirectionalLight::new(towards, Vec3::ONE);
    scene.sun(sun.with_intensity(6.0).with_shadows(true));
    let place = Vec3::new(-1.5, 0.0, 0.0);

    let mut without = require_gpu!(renderer(&scene, false, 0.0));
    let mut with = renderer(&scene, true, 0.0).expect("there is a GPU");
    let direct = light(&scene, &mut without, 1, place);
    let all = light(&scene, &mut with, SETTLED, place);
    let bounced = all - direct;
    assert!(
        bounced.x > 0.05 && bounced.x > 4.0 * bounced.y,
        "{bounced} bounces from a red wall"
    );
}

// REQ-RND-020
#[test]
fn indirect_light_follows_the_lamps() {
    let mut scene = room(&matte(0.7, 0.7, 0.7), false);
    scene.target = FLOOR;
    let mut renderer = require_gpu!(renderer(&scene, true, 1.0));
    let dark = light(&scene, &mut renderer, SETTLED, FLOOR).x;
    // A lamp under the ceiling that shines up only. The floor gets light that bounces.
    let lamp = vibe_engine::renderer::SpotLight::new(Vec3::Y, Vec3::ONE, 10.0, 1.2);
    let place = vibe_engine::core::Transform {
        position: Vec3::new(0.0, 2.0, 0.0),
        ..Default::default()
    };
    renderer
        .world_mut()
        .spawn((place, lamp.with_intensity(30.0)));
    let soon = light(&scene, &mut renderer, 15, FLOOR).x;
    let settled = light(&scene, &mut renderer, 2 * SETTLED, FLOOR).x;
    assert!(settled > dark + 0.1, "{dark} before and {settled} after");
    assert!(
        soon > 0.4 * settled,
        "only {soon} of {settled} after 15 frames"
    );
}

// REQ-RND-020
#[test]
fn reflections_do_not_take_light_away_in_a_room() {
    // The sky is in the mirror direction of the floor, and little of it arrives.
    let smooth = Material {
        roughness: 0.2,
        ..matte(0.5, 0.5, 0.5)
    };
    let mut scene = room(&smooth, true);
    scene.target = FLOOR;
    let shoot = |ssr: bool| {
        let mut renderer = renderer_with(&scene, true, 4.0, ssr)?;
        renderer.run(SETTLED).expect("frames should render");
        Some(scene.shoot_with(&mut renderer, &format!("room_ssr_{ssr}"), 1))
    };
    let without = require_gpu!(shoot(false));
    let with = shoot(true).expect("there is a GPU");
    for x in [-1.5, -0.5, 0.5, 1.5] {
        for z in [-1.5, -0.5, 0.5] {
            let place = Vec3::new(x, 0.0, z);
            let (before, after) = (without.luma(place), with.luma(place));
            assert!(
                after > before * 0.7,
                "{place} went from {before} to {after}"
            );
        }
    }
}

/// A closed room on a floor slab 1 m thick, with walls 1 m thick. Open ground lies 3 m
/// below the slab, wide enough that the probes are about 2 m apart, so that a layer of them
/// lies in the floor and the sky lights the space under it. The floor is smooth, so that it
/// takes both the matt light and the mirrored sky. The camera looks from one corner of the
/// room into the other.
pub(crate) fn room_on_a_slab() -> TestScene {
    let mut scene = TestScene::new(Vec3::new(-3.5, 2.5, -3.5), Vec3::new(3.0, 0.0, 3.0));
    scene.sun(sun_light().with_intensity(0.0));
    let grey = matte(0.7, 0.7, 0.7);
    let floor = Material {
        roughness: 0.3,
        ..grey.clone()
    };
    scene.cube(Vec3::new(0.0, -0.5, 0.0), Vec3::new(12.0, 1.0, 12.0), floor);
    for (place, size) in [
        (Vec3::new(0.0, -3.1, 0.0), Vec3::new(40.0, 0.2, 40.0)),
        (Vec3::new(0.0, 3.75, 0.0), Vec3::new(12.0, 0.5, 12.0)),
        (Vec3::new(-5.5, 1.25, 0.0), Vec3::new(1.0, 4.5, 12.0)),
        (Vec3::new(5.5, 1.25, 0.0), Vec3::new(1.0, 4.5, 12.0)),
        (Vec3::new(0.0, 1.25, -5.5), Vec3::new(12.0, 4.5, 1.0)),
        (Vec3::new(0.0, 1.25, 5.5), Vec3::new(12.0, 4.5, 1.0)),
    ] {
        scene.cube(place, size, grey.clone());
    }
    scene
}

// REQ-RND-063
#[test]
fn the_sky_under_a_floor_does_not_light_the_foot_of_its_walls() {
    let scene = room_on_a_slab();
    let mut renderer = require_gpu!(renderer(&scene, true, 1.0));
    renderer.run(SETTLED).expect("frames should render");
    let image = renderer.render_hdr(1).expect("a frame should render");
    scene.shoot_with(&mut renderer, "room_on_a_slab", 1);
    let light = |place: Vec3| {
        let (x, y) = scene.pixel(place, WIDTH, HEIGHT);
        let pixel = image.get_pixel(x, y).0;
        luma(Vec3::new(pixel[0], pixel[1], pixel[2]))
    };
    let middle = light(FLOOR);
    assert!(middle < 0.02, "{middle} of the sky lights the closed room");
    // Along the two walls that the camera faces, from 5 cm to 1 m away from them.
    for away in [0.05, 0.15, 0.3, 0.5, 1.0] {
        for along in [-3.0, -2.0, -1.0, 0.0, 1.0, 2.0, 3.0] {
            for place in [
                Vec3::new(5.0 - away, 0.0, along),
                Vec3::new(along, 0.0, 5.0 - away),
            ] {
                let edge = light(place);
                assert!(
                    edge < middle + 0.01,
                    "the floor at {place} gets {edge}, its middle {middle}"
                );
            }
        }
    }
}
