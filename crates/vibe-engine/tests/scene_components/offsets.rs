//! Text, packed and live collider poses (REQ-SCENE-050).
use super::*;

#[test]
fn req_scene_050_builder_pose_survives_text_and_spawning() {
    let mut scene = SceneDocument::new("Collider pose");
    let id = scene
        .spawn_cube()
        .collider_with_pose(
            &SceneColliderShape::Box {
                half_x: 0.5,
                half_y: 0.25,
                half_z: 0.125,
            },
            glam::Vec3::new(-1., 2., 3.),
            glam::Vec3::Z * 90.,
        )
        .build();
    let read = through_json(&scene);
    let mut world = world();
    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, &read).expect("scene");
    assert!(warnings.is_empty(), "{warnings:?}");
    let entity = world
        .resource::<EntityIdMap>()
        .get_entity(id)
        .expect("body");
    let collider = world.get::<Collider>(entity).expect("collider");
    assert_eq!(collider.local_position, glam::Vec3::new(-1., 2., 3.));
    assert!(collider
        .local_rotation()
        .mul_vec3(glam::Vec3::X)
        .abs_diff_eq(glam::Vec3::Y, 1e-4));
    let registry = component_registry();
    let runtime = vibe_engine::scene::RuntimeScene::build(
        &read,
        &vibe_engine::scene::SceneSources::files(),
        &registry,
    )
    .expect("build");
    let bytes = runtime.scene.to_bytes().expect("encode");
    let from_bytes = vibe_engine::scene::RuntimeScene::from_bytes(&bytes).expect("decode");
    let mut packed = World::new();
    SceneSpawner::spawn_runtime_with(&mut packed, &from_bytes, &registry).expect("spawn packed");
    let entity = packed
        .resource::<EntityIdMap>()
        .get_entity(id)
        .expect("entity");
    let from_pack = packed.get::<Collider>(entity).expect("packed collider");
    assert_eq!(from_pack.local_position, collider.local_position);
    assert_eq!(
        from_pack.local_rotation_degrees,
        collider.local_rotation_degrees
    );
}

#[test]
fn req_scene_050_invalid_pose_skips_only_the_bad_collider() {
    let mut scene = SceneDocument::from_json(TWO_BODIES).expect("scene");
    let first = scene.entities[0].id;
    let second = scene.entities[1].id;
    scene.entities[0]
        .components
        .get_mut("Collider")
        .expect("collider")
        .0["local_rotation_degrees"] = json!([1., 2.]);
    let mut world = world();
    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, &scene).expect("scene");
    let ids = world.resource::<EntityIdMap>();
    let a = ids.get_entity(first).expect("bad entity");
    let b = ids.get_entity(second).expect("good entity");
    assert!(world.get::<Collider>(a).is_none());
    assert!(world.get::<RigidBodyType>(a).is_some());
    assert!(world.get::<Collider>(b).is_some());
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].to_string().contains("Collider"));
}

#[test]
fn req_scene_050_live_pose_edits_keep_game_values_and_refuse_invalid_data() {
    use vibe_engine::scene::SceneEdit;
    let original = SceneDocument::from_json(TWO_BODIES).expect("scene");
    let id = original.entities[0].id;
    let mut world = world();
    SceneSpawner::spawn(&mut world, &original).expect("scene");
    let entity = world
        .resource::<EntityIdMap>()
        .get_entity(id)
        .expect("body");
    world
        .get_mut::<Collider>(entity)
        .expect("collider")
        .friction = 0.3;
    world
        .get_mut::<Transform>(entity)
        .expect("transform")
        .position
        .x = 8.;
    let mut bad = original.clone();
    bad.entities[0]
        .components
        .get_mut("Collider")
        .expect("collider")
        .0["local_position"] = json!([5., 6.]);
    let warnings = SceneSpawner::apply_edit(&mut world, &SceneEdit::between(&original, &bad), None);
    assert!(!warnings.is_empty());
    assert_eq!(
        world.get::<Collider>(entity).expect("kept").local_position,
        glam::Vec3::ZERO
    );
    let mut good = bad.clone();
    good.entities[0]
        .components
        .get_mut("Collider")
        .expect("collider")
        .0["local_position"] = json!([1., 2., 3.]);
    let warnings = SceneSpawner::apply_edit(&mut world, &SceneEdit::between(&bad, &good), None);
    assert!(warnings.is_empty(), "{warnings:?}");
    let kept = world.get::<Collider>(entity).expect("kept");
    assert_eq!(kept.local_position, glam::Vec3::new(1., 2., 3.));
    assert_eq!(kept.friction, 0.3);
    assert_eq!(world.get::<Transform>(entity).expect("kept").position.x, 8.);
}
