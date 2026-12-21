//! Tests that cameras and lights follow their parents.

use super::*;
use glam::Quat;
use std::f32::consts::FRAC_PI_2;
use vibe_core::systems::compute_global_transforms;
use vibe_core::Parent;
use vibe_renderer::CameraUniformPbr;

fn at(position: Vec3) -> Transform {
    Transform {
        position,
        ..Default::default()
    }
}

/// A parent that is moved, turned to the left and scaled.
fn spawn_parent(world: &mut World) -> Entity {
    let transform = Transform {
        position: Vec3::new(10.0, 0.0, 0.0),
        rotation: Quat::from_rotation_y(FRAC_PI_2),
        scale: Vec3::splat(2.0),
    };
    world.spawn(transform)
}

fn assert_close(actual: Vec3, expected: Vec3) {
    assert!(
        actual.abs_diff_eq(expected, 1e-4),
        "got {actual}, expected {expected}"
    );
}

// REQ-RND-001, criterion 2
#[test]
fn camera_view_follows_the_parent() {
    let mut world = World::new();
    let parent = spawn_parent(&mut world);
    world.spawn((
        at(Vec3::new(0.0, 1.0, -3.0)),
        Camera::default(),
        Parent(parent),
    ));
    compute_global_transforms(&mut world);
    let before = collect_camera_data(&mut world, (1, 1));
    // Turned to the left, the parent's -Z is -X in the world. The parent's
    // scale moves the camera further out, but does not scale the view.
    assert_close(before.position, Vec3::new(4.0, 2.0, 0.0));
    let one_ahead = before.view.transform_point3(Vec3::new(3.0, 2.0, 0.0));
    assert_close(one_ahead, Vec3::NEG_Z);

    world
        .get_mut::<Transform>(parent)
        .expect("parent has a transform")
        .position
        .z = 5.0;
    compute_global_transforms(&mut world);
    let after = collect_camera_data(&mut world, (1, 1));
    assert_close(after.position, Vec3::new(4.0, 2.0, 5.0));
}

// REQ-RND-001, criterion 3
#[test]
fn camera_at_the_origin_has_a_finite_view() {
    let mut world = World::new();
    world.spawn((Transform::default(), Camera::default()));
    compute_global_transforms(&mut world);
    let camera = collect_camera_data(&mut world, (1, 1));
    assert!(camera.view.is_finite());
    assert_close(camera.view.transform_point3(Vec3::NEG_Z), Vec3::NEG_Z);
}

// REQ-RND-001, criterion 4
#[test]
fn shading_uses_the_world_position_of_the_camera() {
    let mut world = World::new();
    let parent = spawn_parent(&mut world);
    world.spawn((at(Vec3::Y), Camera::default(), Parent(parent)));
    compute_global_transforms(&mut world);
    let camera = collect_camera_data(&mut world, (1, 1));
    let uniform = CameraUniformPbr::from_matrices(camera.view, camera.projection, camera.position);
    let [x, y, z, _] = uniform.camera_position;
    assert_close(Vec3::new(x, y, z), Vec3::new(10.0, 2.0, 0.0));
    assert_close(camera.view.transform_point3(Vec3::new(x, y, z)), Vec3::ZERO);
}

// REQ-RND-002, criterion 2
#[test]
fn point_and_spot_lights_follow_their_parent() {
    let mut world = World::new();
    let parent = spawn_parent(&mut world);
    let local = at(Vec3::new(0.0, 1.0, -3.0));
    world.spawn((local, PointLight::default(), Parent(parent)));
    world.spawn((local, SpotLight::default(), Parent(parent)));
    compute_global_transforms(&mut world);
    let lights = collect_lights(&mut world);
    let expected = Vec3::new(4.0, 2.0, 0.0);
    assert_close(lights.point[0].0, expected);
    assert_close(lights.spot[0].0, expected);
}

// REQ-RND-009, criterion 6
#[test]
fn only_models_can_be_drawn_without_a_material() {
    let mut world = World::new();
    world.spawn((Transform::default(), Mesh::cube()));
    world.spawn((Transform::default(), Mesh::asset("car.glb")));
    world.spawn((Transform::default(), Mesh::cube(), Material::default()));
    compute_global_transforms(&mut world);
    let entities = collect_renderable_entities(&mut world);
    assert_eq!(entities.len(), 2);
    let model = entities.iter().find(|entity| entity.material.is_none());
    let model = model.expect("the model is drawn");
    assert!(matches!(model.mesh.as_ref(), MeshSource::Asset(path) if path == "car.glb"));
}

// REQ-CORE-005, criterion 2
#[test]
fn a_cycle_of_parents_does_not_hang_the_reading_of_the_world() {
    let mut world = World::new();
    let first = world.spawn(at(Vec3::X));
    let second = world.spawn((at(Vec3::Y), Camera::default(), Parent(first)));
    world.insert(first, Parent(second));
    world.spawn((at(Vec3::Z), PointLight::default(), Parent(second)));

    compute_global_transforms(&mut world);
    let camera = collect_camera_data(&mut world, (1, 1));
    let lights = collect_lights(&mut world);

    // The world transforms of a cycle are computed once each, so they have some value.
    assert!(camera.position.is_finite());
    assert_eq!(lights.point.len(), 1);
}

#[test]
fn req_scene_054_extract_only_surviving_units() {
    use crate::scene::{RuntimeEntity, SceneSpawner};

    let mut app = crate::Game::new().into_app();
    let world = app.world_mut();
    let mut spawn = None;
    for n in 1..=3 {
        let unit = RuntimeEntity {
            id: uuid::Uuid::from_u128(n),
            name: format!("cube {n}"),
            source_ids: vec![],
            parent: None,
            transform: Transform::default(),
            tags: vec![],
            components: vec![],
            ids_in_text: vec![],
        };
        let put = SceneSpawner::spawn_runtime_unit_reporting(world, spawn, &[unit]);
        spawn = Some(put.expect("unit").0);
    }
    let handle = spawn.expect("spawn");
    let members = SceneSpawner::entities(world, handle).expect("spawn members");
    for &entity in &members {
        world.insert(entity, (Mesh::cube(), Material::default()));
    }
    compute_global_transforms(world);
    let camera = collect_camera_data(world, (100, 100));
    for left in (0..=3).rev() {
        let frame = extract_from(world, camera);
        let seen: Vec<_> = frame.entities.iter().map(|object| object.entity).collect();
        assert_eq!(seen.len(), left);
        assert!(members[..left].iter().all(|member| seen.contains(member)));
        if left > 0 {
            let more = SceneSpawner::despawn_last_unit(world, handle).expect("unit removed");
            assert_eq!(more, left > 1);
        }
    }
}
