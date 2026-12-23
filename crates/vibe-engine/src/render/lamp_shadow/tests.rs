//! REQ-RND-090. Resolve the same reference that the editor stores and follow live branches.
use super::*;
use glam::Vec3;
use serde_json::json;
use uuid::Uuid;
use vibe_core::{Parent, Transform};
use vibe_scene::{ComponentData, EntityIdMap, SceneBuilderExt, SceneDocument, SceneSpawner};

const MARK: &str = "ExcludeFromLampShadow";

fn lamp() -> PointLight {
    PointLight::new(Vec3::ONE, 10.0).with_shadows(true)
}

fn mark(entity: Entity) -> ExcludeFromLampShadow {
    ExcludeFromLampShadow {
        lamp: Some(EntityRef::new(Uuid::new_v4(), entity)),
    }
}

#[test]
fn req_rnd_090_scene_reference_to_a_lamp_inside_the_bowl_survives_pickup() {
    let mut scene = SceneDocument::new("Pedestal");
    let bowl = scene.spawn("Bowl").build();
    let lid = scene.spawn("Lid").parent(bowl).build();
    let sun = scene
        .spawn("Ember")
        .parent(bowl)
        .component("PointLight", &lamp())
        .build();
    let data = json!({"lamp": sun});
    scene
        .get_entity_mut(bowl)
        .expect("bowl")
        .components
        .insert(MARK.into(), ComponentData(data.clone()));
    let registry = crate::component_registry();
    let types = registry.component_types();
    let description = types.get(MARK).expect("available in the Inspector");
    assert_eq!(description.fields.get("lamp"), Some(&FieldKind::Entity));
    let bytes = serde_json::to_vec(&scene).expect("write scene");
    let scene = serde_json::from_slice(&bytes).expect("read scene");
    let mut world = World::new();
    let (_, warnings) = SceneSpawner::spawn_with(&mut world, &scene, &registry).expect("spawn");
    assert!(warnings.is_empty(), "{warnings:?}");
    let ids = world.resource::<EntityIdMap>();
    let [bowl, lid, sun] = [bowl, lid, sun].map(|id| ids.get_entity(id).expect("spawned entity"));
    assert_eq!(registry.component_value(MARK, &world, bowl), Some(data));
    let expected = HashSet::from([bowl, lid, sun]);
    assert_eq!(*collect(&mut world)[&sun], expected);
    let hand = world.spawn(Transform::default());
    world.set_parent(bowl, hand).expect("pick up bowl");
    assert_eq!(*collect(&mut world)[&sun], expected);
}

#[test]
fn req_rnd_090_nested_marks_add_and_follow_reparenting_and_activation() {
    let mut world = World::new();
    let a = world.spawn(lamp());
    let b = world.spawn(lamp());
    let bowl = world.spawn(mark(a));
    let lid = world.spawn((Parent(bowl), mark(b)));
    let clasp = world.spawn(Parent(lid));
    let sets = collect(&mut world);
    assert_eq!(*sets[&a], HashSet::from([bowl, lid, clasp]));
    assert_eq!(*sets[&b], HashSet::from([lid, clasp]));
    world.set_active(bowl, false);
    world.apply_activation();
    assert!(collect(&mut world).is_empty());
    world.set_active(bowl, true);
    world.apply_activation();
    assert_eq!(collect(&mut world), sets);
    world
        .set_parent(clasp, bowl)
        .expect("detach clasp from lid");
    assert_eq!(*collect(&mut world)[&b], HashSet::from([lid]));
}

#[test]
fn req_rnd_090_empty_disabled_and_despawned_lamp_references_have_no_effect() {
    let mut world = World::new();
    let target = world.spawn(Transform::default());
    let empty = world.spawn(ExcludeFromLampShadow::default());
    let marked = world.spawn(mark(target));
    assert!(collect(&mut world).is_empty());
    world.insert(target, lamp().with_shadows(false));
    assert!(collect(&mut world).is_empty());
    world.insert(target, lamp());
    assert_eq!(collect(&mut world).len(), 1);
    world.despawn(target);
    world.spawn(lamp());
    assert!(collect(&mut world).is_empty());
    world.despawn(empty);
    world.remove::<ExcludeFromLampShadow>(marked);
    assert!(collect(&mut world).is_empty());
}

#[test]
fn req_rnd_090_an_unknown_scene_id_gives_one_load_warning() {
    let mut scene = SceneDocument::new("Broken reference");
    scene
        .spawn("Root")
        .component(MARK, &json!({"lamp": Uuid::new_v4()}))
        .build();
    let mut world = World::new();
    let (_, warnings) =
        SceneSpawner::spawn_with(&mut world, &scene, &crate::component_registry()).expect("load");
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].to_string().contains("no spawned entity"));
    assert!(collect(&mut world).is_empty());
}

#[test]
fn req_rnd_090_exclusion_follows_its_lamp_when_the_camera_reassigns_faces() {
    use crate::render::extraction::{build_lighting, collect_lights};
    use vibe_renderer::local_shadows::assign_local_shadows;
    let mut world = World::new();
    let near = Vec3::ZERO;
    let far = Vec3::X * 50.0;
    let a = world.spawn((lamp(), Transform::from_position(near)));
    let spot = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 10.0, 0.8).with_shadows(true);
    world.spawn((spot, Transform::from_position(far)));
    let root = world.spawn(mark(a));
    vibe_core::systems::compute_global_transforms(&mut world);
    let lights = collect_lights(&mut world);
    for (eye, first) in [(near, 0), (far, 1)] {
        let mut lighting = build_lighting(&lights);
        let faces =
            assign_local_shadows(&mut lighting.lamps, &lights.point, &lights.spot, eye, None);
        let skips = lights.excluded_by_layer(&lighting.lamps, faces.len());
        assert_eq!(skips.len(), 7);
        for (face, set) in skips.iter().enumerate() {
            assert_eq!(
                set.as_ref().is_some_and(|s| s.contains(&root)),
                (first..first + 6).contains(&face)
            );
        }
    }
}

#[test]
fn req_rnd_090_each_lamp_knows_its_set_for_the_probes() {
    use crate::render::extraction::{build_lighting, collect_lights};
    let mut world = World::new();
    let [a, plain, c] = [0.0, 1.0, 2.0].map(|x| {
        let place = Transform::from_position(Vec3::X * x);
        world.spawn((lamp(), place))
    });
    let [of_a, of_c] = [a, c].map(|lamp| world.spawn(mark(lamp)));
    vibe_core::systems::compute_global_transforms(&mut world);
    let lights = collect_lights(&mut world);
    let mut lighting = build_lighting(&lights);
    let sets = lights.exclude_in_probes(&mut lighting.lamps);
    let set_of = |lamp: Entity| {
        let index = lights.lamp_entities.iter().position(|(e, _)| *e == lamp);
        lighting.lamps[index.expect("the lamp is lit")].cone[3] as usize
    };
    assert_eq!(set_of(plain), 0);
    for (lamp, marked) in [(a, of_a), (c, of_c)] {
        assert_eq!(*sets[set_of(lamp) - 1], HashSet::from([marked]));
    }
}
