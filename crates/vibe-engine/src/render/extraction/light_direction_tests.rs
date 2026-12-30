//! Tests that lights turn with their entity.

use super::*;
use std::f32::consts::FRAC_PI_2;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Parent;
use vibe_renderer::{AmbientGround, AmbientLight, DirectionalLight, PointLight, SpotLight};

fn turned(rotation: Quat) -> Transform {
    Transform {
        rotation,
        ..Default::default()
    }
}

fn assert_close(actual: Vec3, expected: Vec3) {
    assert!(
        actual.abs_diff_eq(expected, 1e-5),
        "got {actual}, expected {expected}"
    );
}

// REQ-RND-003, criteria 1 and 3
#[test]
fn light_direction_follows_the_entity_rotation() {
    let mut world = World::new();
    let rotation = Quat::from_rotation_y(FRAC_PI_2);
    world.spawn((
        turned(rotation),
        SpotLight::new(Vec3::X, Vec3::ONE, 10.0, 0.5),
    ));
    world.spawn((turned(rotation), DirectionalLight::new(Vec3::X, Vec3::ONE)));
    compute_global_transforms(&mut world);
    let lights = collect_lights(&mut world);
    assert_close(lights.spot[0].1.direction, Vec3::NEG_Z);
    assert_close(lights.directional[0].direction, Vec3::NEG_Z);
}

// REQ-RND-003, criterion 2
#[test]
fn light_direction_follows_all_ancestors() {
    let mut world = World::new();
    let quarter = turned(Quat::from_rotation_z(FRAC_PI_2));
    let grandparent = world.spawn(quarter);
    let parent = world.spawn((quarter, Parent(grandparent)));
    world.spawn((Transform::default(), SpotLight::default(), Parent(parent)));
    compute_global_transforms(&mut world);
    let lights = collect_lights(&mut world);
    // Two quarter turns make the light that points down point up.
    assert_close(lights.spot[0].1.direction, Vec3::Y);
}

// REQ-RND-003, criterion 4
#[test]
fn lights_without_rotation_point_down_by_default() {
    let mut world = World::new();
    world.spawn((Transform::default(), SpotLight::default()));
    world.spawn((Transform::default(), DirectionalLight::default()));
    // A light does not need a transform.
    world.spawn(DirectionalLight::default());
    compute_global_transforms(&mut world);
    let lights = collect_lights(&mut world);
    assert_close(lights.spot[0].1.direction, Vec3::NEG_Y);
    assert_eq!(lights.directional.len(), 2);
    for light in &lights.directional {
        assert_close(light.direction, Vec3::NEG_Y);
    }
}

#[test]
fn req_editor_288_ambient_keeps_the_fallback_but_a_local_light_removes_it() {
    let mut world = World::new();
    world.insert_resource(AmbientLight::default());
    let lights = build_lighting(&collect_lights(&mut world));
    assert_eq!(lights.uniform.num_directional, 1);
    let (_, lux) = lights.sun().expect("fallback");
    assert!((lux - std::f32::consts::PI).abs() < 1e-5);
    for spot in [false, true] {
        let mut world = World::new();
        if spot {
            world.spawn((Transform::default(), SpotLight::default()));
        } else {
            world.spawn((Transform::default(), PointLight::default()));
        }
        let lights = build_lighting(&collect_lights(&mut world));
        assert_eq!(lights.uniform.num_directional, 0);
        assert!(lights.sun().is_none());
    }
}

// REQ-RND-168, criterion 1
#[test]
fn req_rnd_168_the_lights_carry_the_ground_only_of_a_world_that_states_it() {
    let mut world = World::new();
    let lights = build_lighting(&collect_lights(&mut world));
    assert_eq!(lights.uniform.ground, 0, "no ground is stated");
    world.insert_resource(AmbientGround::new(Vec3::new(1.0, 0.0, 0.0)));
    let lights = build_lighting(&collect_lights(&mut world));
    assert_eq!(lights.uniform.ground, 1 << 30 | 1023);
    world.remove_resource::<AmbientGround>();
    let lights = build_lighting(&collect_lights(&mut world));
    assert_eq!(lights.uniform.ground, 0, "the ground has gone");
}
