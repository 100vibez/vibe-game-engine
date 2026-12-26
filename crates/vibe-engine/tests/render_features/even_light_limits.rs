//! Light that bounces changes evenly also where it is far brighter than white, where the picture
//! gets another exposure or contrast, and in very white rooms (REQ-RND-105).

use vibe_engine::math::Vec3;
use vibe_engine::prelude::{Entity, Transform};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, AutoExposure, Exposure, IndirectLight, Material, Mesh, PointLight, RenderConfig,
    SceneBouncedLight, SceneGrade, SpotLight, Tonemapping,
};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;
use crate::even_light::{
    parts, room, room_of, room_with, set_lamp, settled, switched_to, watch, LARGEST_STEP, POWER,
};

/// A closed grey room 2.5 m wide with a lamp in its middle. It has less than 1,024 probes, so
/// that each is measured in every frame and rests soon.
fn small_room(power: f32) -> Option<HeadlessRenderer> {
    let mut scene = TestScene::new(Vec3::new(1.0, 2.0, 1.0), Vec3::new(-0.6, 0.0, -0.8));
    for side in [Vec3::X, Vec3::Y, Vec3::Z] {
        for way in [-1.375, 1.375] {
            let size = Vec3::splat(3.0) - side * 2.75;
            scene.cube(Vec3::Y * 1.25 + side * way, size, matte(0.5, 0.5, 0.5));
        }
    }
    let light = PointLight::new(Vec3::ONE, 1000.0).with_intensity(power);
    let lamp = scene.doc.spawn("Lamp").position(0.0, 1.25, 0.0);
    let _ = lamp.component("PointLight", &light).build();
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
    Some(renderer)
}

fn brightest(renderer: &mut HeadlessRenderer, frames: u32) -> f32 {
    let image = renderer.render(frames).expect("frames should render");
    parts(&image).into_iter().fold(0.0, f32::max)
}

// Criterion 3. The shown light goes a long way then, and has to arrive also when the probes have
// rested for long.
#[test]
fn req_rnd_105_light_a_thousand_times_white_leaves_nothing_behind() {
    for rate in [60.0, 240.0] {
        let mut renderer = require_gpu!(small_room(10_000.0));
        settled(&mut renderer);
        renderer.set_frame_seconds(1.0 / rate);
        set_lamp(&mut renderer, 0.0);
        let left = brightest(&mut renderer, 1_200 * (rate / 60.0) as u32);
        println!("{rate} frames a second: {left} left");
        assert!(left <= 1.0, "{left} at {rate}");
    }
}

// Criterion 1. The picture is made 16 times brighter after the probes were read.
#[test]
fn req_rnd_105_steps_stay_small_when_the_picture_gets_a_higher_exposure() {
    let stops = 4.0;
    for tonemapping in [Tonemapping::ACES, Tonemapping::AgX] {
        let config = RenderConfig {
            exposure: Exposure::Adapting(AutoExposure {
                lowest: stops,
                highest: stops,
                ..Default::default()
            }),
            tonemapping,
            ..Default::default()
        };
        let power = POWER / 16.0;
        let mut renderer = require_gpu!(room_with(config, power));
        let means = switched_to(&mut renderer, power);
        assert!(means[0] > 50.0, "{means:?}");
    }
}

// The contrast of the colour grading makes steps larger, and near black a lower one does.
#[test]
fn req_rnd_105_steps_stay_small_with_another_contrast() {
    for contrast in [2.0, 0.6] {
        let mut renderer = require_gpu!(room(POWER, false));
        renderer.world_mut().insert_resource(SceneGrade {
            contrast,
            ..Default::default()
        });
        switched_to(&mut renderer, POWER);
    }
}

// A probe that the box covers falls out of use. When the picture has passed to the probes of the
// new scene, it still counts for a while, and has to be read with what it saw before.
#[test]
fn req_rnd_105_a_box_that_covers_a_probe_makes_no_later_step() {
    let mut renderer = require_gpu!(room(POWER, false));
    settled(&mut renderer);
    let world = renderer.world_mut();
    let mut cubes = world.query::<(Entity, &Mesh, &Material)>();
    let (_, mesh, material) = cubes.iter(world).next().expect("a wall");
    let look = (mesh.clone(), material.clone());
    let place = Transform {
        scale: Vec3::splat(0.8),
        ..Transform::from_position(Vec3::new(0.4, 0.4, 2.6))
    };
    world.spawn((place, look.0, look.1));
    // The box itself is in the picture at once.
    let first = parts(&renderer.render(2).expect("frames should render"));
    let (step, at, _) = watch(&mut renderer, first, 250);
    println!("covered: largest step {step} in {at}");
    assert!(step <= LARGEST_STEP, "{step} in {at}");
}

// Issue #1322, for the whitest walls that criterion 3 names: light bounces between them for long.
#[test]
fn req_rnd_105_the_whitest_rooms_go_dark_when_their_lamp_goes_off() {
    for (albedo, power) in [(0.9, 0.1), (0.95, 0.05)] {
        let mut renderer = require_gpu!(room_of(albedo, power * POWER, false));
        let lit = settled(&mut renderer).into_iter().fold(0.0, f32::max);
        set_lamp(&mut renderer, 0.0);
        // The probes are measured longer than those of a grey room.
        for _ in 0..40 {
            renderer.run(100).expect("frames should render");
            if renderer.probes_rest() == Some(true) {
                break;
            }
        }
        assert_eq!(renderer.probes_rest(), Some(true));
        let left = brightest(&mut renderer, 1);
        println!("walls of {albedo}: {lit}, then {left}");
        assert!(lit > 100.0 && left <= 1.0, "{albedo}: {lit}, then {left}");
    }
}

/// Lights a small patch of the floor in the half that the camera does not see, and returns the
/// parts of each of the next 600 pictures. The light rests before the last of them.
fn after_a_narrow_lamp_goes_on(renderer: &mut HeadlessRenderer) -> Vec<Vec<f32>> {
    settled(renderer);
    let place = Vec3::new(-1.8, 5.0, -1.5);
    let lamp = SpotLight {
        direction: (Vec3::new(-2.2, 0.0, -2.2) - place).normalize(),
        color: Vec3::ONE,
        intensity: 1_500.0,
        range: 1_000.0,
        inner_angle: 0.18,
        outer_angle: 0.2,
        cast_shadows: true,
        ..Default::default()
    };
    let world = renderer.world_mut();
    world.spawn((Transform::from_position(place), lamp));
    let pictures = (0..600).map(|_| parts(&renderer.render(1).expect("a frame should render")));
    let pictures = pictures.collect();
    assert_eq!(renderer.probes_rest(), Some(true));
    pictures
}

// Issue #1427. Few rays of a probe reach the patch, so one measurement says little: a picture that
// goes by a single one leaves its light and comes back.
#[test]
fn req_rnd_105_the_light_of_a_narrow_lamp_does_not_wander() {
    // The second scene lets light change at once.
    for (largest_step, limit) in [(2.0, LARGEST_STEP), (0.0, 4.0)] {
        let mut renderer = require_gpu!(room(0.0, false));
        renderer.world_mut().insert_resource(SceneBouncedLight {
            largest_step,
            ..Default::default()
        });
        let pictures = after_a_narrow_lamp_goes_on(&mut renderer);
        let most = |a: &[f32], b: &[f32]| {
            let apart = a.iter().zip(b).map(|(a, b)| (a - b).abs());
            apart.fold(0.0, f32::max)
        };
        // Until then the light is still arriving.
        let late = &pictures[200..];
        let rest = late.last().expect("pictures");
        let from_rest = late.iter().map(|now| most(now, rest)).fold(0.0, f32::max);
        let steps = late.windows(2).map(|two| most(&two[0], &two[1]));
        let step = steps.fold(0.0, f32::max);
        println!("narrow lamp, steps of {largest_step}: {from_rest} from rest, step {step}");
        assert!(from_rest <= 15.0, "{from_rest} from rest");
        assert!(step <= limit, "{step}");
    }
}
