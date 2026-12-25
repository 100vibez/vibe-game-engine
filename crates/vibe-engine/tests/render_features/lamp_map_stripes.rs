//! Surfaces do not shadow themselves in the maps of lamps, and things keep the foot of their
//! shadow (issue #1327).
//!
//! The ground is the top of a ball: from below the lamp outwards, it slopes more and more. No
//! place of a ball hides another one that is lit, so its picture has to be that without shadows.

use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, LampShadows, Mesh, PointLight, PrimitiveType, RenderConfig, SpotLight,
};

/// Above the top of the ball, which is at the origin.
const LAMP: Vec3 = Vec3::new(1.5, 4.7, 0.5);
const BALL: f32 = 4.0;
const RANGE: f32 = 30.0;

fn configuration() -> RenderConfig {
    let mut config = RenderConfig {
        lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
        ..screen_effects(false)
    };
    config.debug.uniform_sky = Some(0.0);
    config
}

fn no_ambient(renderer: &mut HeadlessRenderer) {
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
}

/// Adds the lamp: a spot light that points down, or a point light.
fn lamp(renderer: &mut HeadlessRenderer, outer_degrees: Option<f32>, shadows: bool) -> Entity {
    let place = Transform::from_position(LAMP);
    let world = renderer.world_mut();
    let Some(outer) = outer_degrees.map(f32::to_radians) else {
        let light = PointLight::new(Vec3::ONE, RANGE).with_intensity(60.0);
        return world.spawn((place, light.with_shadows(shadows)));
    };
    let light = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, RANGE, outer).with_intensity(60.0);
    world.spawn((place, light.with_inner_angle(0.6).with_shadows(shadows)))
}

#[test]
fn sloping_ground_does_not_shadow_itself_in_the_map_of_a_lamp() {
    let scene = TestScene::new(Vec3::new(0.3, 1.6, 4.5), Vec3::new(0.3, 0.0, -1.0));
    let mut missed = Vec::new();
    for outer in [Some(45.0), Some(56.0), Some(70.0), Some(80.0), None] {
        let shots = [true, false].map(|shadows| {
            let mut renderer = scene.renderer(&configuration())?;
            no_ambient(&mut renderer);
            let shape = PrimitiveType::Sphere { subdivisions: 128 };
            renderer.world_mut().spawn((
                Transform::from_position(Vec3::NEG_Y * BALL).with_scale(Vec3::splat(2.0 * BALL)),
                Mesh::primitive(shape),
                matte(0.8, 0.83, 0.88),
            ));
            lamp(&mut renderer, outer, shadows);
            let name = format!("lamp_stripes_{outer:?}_{shadows}");
            Some(scene.shoot_with(&mut renderer, &name, 1))
        });
        let [with, without] = shots;
        let (with, without) = (require_gpu!(with), require_gpu!(without));
        assert!(without.luma(Vec3::ZERO) > 0.2, "the ground is lit");
        let difference = with.difference(&without) * 255.0;
        if difference > 0.05 {
            missed.push((outer, difference));
        }
    }
    assert!(missed.is_empty(), "the ground shadows itself: {missed:?}");
}

/// Things on a flat floor that a lamp at their side lights: a post, a wheel and a fence. The
/// places are just behind the foot of each, and one place in the open.
#[test]
fn things_keep_the_foot_of_their_shadow_in_the_map_of_a_lamp() {
    let mut scene = TestScene::with_floor(Vec3::new(1.9, 1.5, 1.5), Vec3::new(0.0, 0.1, 0.0));
    let paint = matte(0.05, 0.05, 0.05);
    scene.cube(
        Vec3::new(-1.0, 0.75, 0.0),
        Vec3::new(0.12, 1.5, 0.12),
        paint.clone(),
    );
    scene.sphere(Vec3::new(0.0, 0.3, 0.0), 0.6, paint.clone());
    for rail in 0..3 {
        let height = 0.06 + 0.3 * rail as f32;
        let size = Vec3::new(0.03, 0.12, 0.9);
        scene.cube(Vec3::new(1.0, height, 0.0), size, paint.clone());
    }
    let mut leaks = Vec::new();
    for (outer, most) in [(Some(45.0), 0.05), (Some(70.0), 0.1), (None, 0.05)] {
        let [with, without] = [true, false].map(|shadows| {
            let mut renderer = scene.renderer(&configuration())?;
            no_ambient(&mut renderer);
            let lamp = lamp(&mut renderer, outer, shadows);
            let world = renderer.world_mut();
            let mut place = world.get_mut::<Transform>(lamp).expect("the lamp");
            // To the left of all three, so that their shadows go to the right.
            place.position = Vec3::new(-1.5, 3.0, 0.0);
            let name = format!("lamp_feet_{outer:?}_{shadows}");
            Some(scene.shoot_with(&mut renderer, &name, 1))
        });
        let (with, without) = (require_gpu!(with), require_gpu!(without));
        for (thing, foot) in [("post", -0.94), ("wheel", 0.15), ("fence", 1.015)] {
            let behind = [0.02, 0.04, 0.06].map(|at| {
                let place = Vec3::new(foot + at, 0.0, 0.0);
                assert!(
                    without.luma(place) > 0.02,
                    "{outer:?}: no light behind the {thing}"
                );
                with.luma(place) / without.luma(place)
            });
            let brightest = behind.into_iter().fold(0.0, f32::max);
            if brightest > most {
                leaks.push((outer, thing, behind));
            }
        }
    }
    assert!(leaks.is_empty(), "light leaks under things: {leaks:.3?}");
}
