//! Tests that lights turn with their entity.

use super::*;
use std::f32::consts::FRAC_PI_2;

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
    let lights = collect_lights(&mut world);
    assert_close(lights.spot[0].1.direction, Vec3::NEG_Z);
    assert_close(lights.directional[0].direction, Vec3::NEG_Z);
}

// REQ-RND-003, criterion 2
#[test]
fn light_direction_follows_all_ancestors() {
    let mut world = World::new();
    let quarter = turned(Quat::from_rotation_z(FRAC_PI_2));
    let grandparent = world.spawn(quarter).id();
    let parent = world.spawn((quarter, Parent(grandparent))).id();
    world.spawn((Transform::default(), SpotLight::default(), Parent(parent)));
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
    let lights = collect_lights(&mut world);
    assert_close(lights.spot[0].1.direction, Vec3::NEG_Y);
    assert_eq!(lights.directional.len(), 2);
    for light in &lights.directional {
        assert_close(light.direction, Vec3::NEG_Y);
    }
}
