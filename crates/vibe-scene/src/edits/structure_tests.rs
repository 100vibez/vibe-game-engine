//! Entities added to and removed from a spawned scene by an edit (REQ-SCENE-048).

use glam::Vec3;
use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_core::{Children, ChildrenIds, Name, Parent, Transform};
use vibe_renderer::PointLight;

use super::*;
use crate::{
    derived_id, ComponentData, EntityData, EntityIdMap, InScene, SceneDocument, SceneError,
    SceneHandle, SceneSources, SceneSpawner,
};

/// A scene with a lamp, a crate under the lamp, and a camera.
fn yard() -> SceneDocument {
    let mut scene = SceneDocument::new("Yard");
    let lamp = EntityData::new("Lamp")
        .with_transform(Transform::from_xyz(0.0, 3.0, 0.0))
        .with_component("PointLight", light(10.0));
    let crate_box = EntityData::new("Crate").with_parent(lamp.id);
    scene.entities = vec![lamp, crate_box, EntityData::new("Camera")];
    scene
}

fn light(range: f32) -> ComponentData {
    let light = PointLight::new(Vec3::ONE, range);
    ComponentData::from_value(&light).expect("the light is written")
}

/// The scene spawned into a world of its own.
fn spawned(scene: &SceneDocument) -> (World, SceneHandle) {
    let mut world = World::new();
    let handle = SceneSpawner::spawn(&mut world, scene).expect("the scene spawns");
    (world, handle)
}

/// The entity of the id, when it is alive.
fn entity(world: &World, id: Uuid) -> Option<Entity> {
    let entity = world.resource::<EntityIdMap>().get_entity(id);
    entity.filter(|entity| world.contains(*entity))
}

fn name(world: &World, id: Uuid) -> Option<&str> {
    world.get::<Name>(entity(world, id)?).map(Name::as_str)
}

/// Puts the change from `before` to `after` on the world, which has to give no warning.
fn apply(world: &mut World, before: &SceneDocument, after: &SceneDocument, into: SceneHandle) {
    let edit = SceneEdit::between(before, after);
    let warnings = SceneSpawner::apply_edit(world, &edit, Some(into));
    assert_eq!(warnings, [], "{edit:#?}");
}

#[test]
fn req_scene_048_an_added_entity_is_spawned_into_the_spawn_under_its_parent() {
    let before = yard();
    let (mut world, handle) = spawned(&before);
    let mut after = before.clone();
    let lamp = before.entities[0].id;
    let added = EntityData::new("Second lamp")
        .with_parent(lamp)
        .with_component("PointLight", light(4.0));
    after.entities.push(added.clone());

    apply(&mut world, &before, &after, handle);

    let made = entity(&world, added.id).expect("spawned");
    assert_eq!(world.get::<InScene>(made), Some(&InScene(handle)));
    let light = world.get::<PointLight>(made).expect("a light");
    assert_eq!(light.range, 4.0);
    let parent = entity(&world, lamp).expect("the lamp");
    assert_eq!(world.get::<Parent>(made).map(|p| p.0), Some(parent));
    let ids = world.get::<ChildrenIds>(parent).expect("children");
    assert!(ids.0.contains(&added.id));
    assert!(SceneSpawner::entities(&world, handle)
        .expect("the spawn")
        .contains(&made));
    SceneSpawner::despawn(&mut world, handle).expect("removed");
    assert_eq!(
        world.entity_count(),
        0,
        "the removal of the spawn takes it too"
    );
}

#[test]
fn req_scene_048_a_parent_is_spawned_before_the_entities_under_it() {
    let before = yard();
    let (mut world, handle) = spawned(&before);
    let parent = EntityData::new("Shelf");
    let child = EntityData::new("Book").with_parent(parent.id);
    let edit = SceneEdit {
        scene: before.id,
        added: vec![child.clone(), parent.clone()],
        ..SceneEdit::default()
    };

    assert_eq!(
        SceneSpawner::apply_edit(&mut world, &edit, Some(handle)),
        []
    );

    let shelf = entity(&world, parent.id).expect("the shelf");
    let book = entity(&world, child.id).expect("the book");
    assert_eq!(world.get::<Parent>(book).map(|p| p.0), Some(shelf));
    let order: Vec<Uuid> = SceneEdit::between(&before, &{
        let mut after = before.clone();
        after.entities.extend([child.clone(), parent.clone()]);
        after
    })
    .added
    .iter()
    .map(|entity| entity.id)
    .collect();
    assert_eq!(
        order,
        [parent.id, child.id],
        "the comparison puts the parent first"
    );
}

#[test]
fn req_scene_048_a_removed_entity_goes_with_everything_under_it() {
    let before = yard();
    let (mut world, handle) = spawned(&before);
    let lamp = before.entities[0].id;
    let crate_id = before.entities[1].id;
    // The game made a spark under the crate.
    let crate_entity = entity(&world, crate_id).expect("the crate");
    let spark = world.spawn(Name::new("Spark"));
    world
        .set_parent(spark, crate_entity)
        .expect("under the crate");
    let mut after = before.clone();
    after.entities[0].enabled = false;

    apply(&mut world, &before, &after, handle);

    assert_eq!((name(&world, lamp), name(&world, crate_id)), (None, None));
    assert!(
        !world.contains(spark),
        "what the game made under it goes too"
    );
    let ids = world.resource::<EntityIdMap>();
    assert_eq!(
        (ids.get_entity(lamp), ids.get_entity(crate_id)),
        (None, None)
    );
    let left = SceneSpawner::entities(&world, handle).expect("the spawn");
    assert_eq!(left.len(), 1, "the camera");

    // Enabled again, both are back, the crate under the lamp.
    apply(&mut world, &after, &before, handle);
    let lamp_entity = entity(&world, lamp).expect("the lamp is back");
    let crate_entity = entity(&world, crate_id).expect("the crate is back");
    assert_eq!(
        world.get::<Parent>(crate_entity).map(|p| p.0),
        Some(lamp_entity)
    );
}

#[test]
fn req_scene_048_an_entity_removed_and_added_in_one_edit_is_spawned_anew() {
    let mut before = yard();
    before.entities[0] = before.entities[0].clone().with_instance("A.vscene");
    let mut after = before.clone();
    after.entities[0] = after.entities[0].clone().with_instance("B.vscene");
    after.entities[0].name = "Lamp of B".into();
    let mut world = World::new();
    let plain = |scene: &SceneDocument| {
        let mut plain = scene.clone();
        plain
            .entities
            .iter_mut()
            .for_each(|entity| entity.instance = None);
        plain
    };
    let handle = SceneSpawner::spawn(&mut world, &plain(&before)).expect("spawned");
    let lamp = before.entities[0].id;
    let old = entity(&world, lamp).expect("the lamp");

    apply(&mut world, &before, &after, handle);

    let new = entity(&world, lamp).expect("the lamp again");
    assert_ne!(new, old, "removed first, then added");
    assert_eq!(name(&world, lamp), Some("Lamp of B"));
    let crate_entity = entity(&world, before.entities[1].id).expect("the crate stays");
    assert_eq!(world.get::<Parent>(crate_entity).map(|p| p.0), Some(new));
    let children = world.get::<Children>(new).expect("children");
    assert_eq!(children.len(), 1);
}

/// A tree of two parts, a trunk and a crown on it.
fn tree() -> SceneDocument {
    let mut tree = SceneDocument::new("Tree");
    let trunk = EntityData::with_id(Uuid::from_u128(0x71), "Trunk");
    let crown = EntityData::with_id(Uuid::from_u128(0x72), "Crown").with_parent(trunk.id);
    tree.entities = vec![trunk, crown];
    tree
}

fn sources() -> SceneSources {
    SceneSources::new(|path| match path {
        "Tree.vscene" => Ok(tree()),
        _ => Err(SceneError::Io(std::io::ErrorKind::NotFound.into())),
    })
}

#[test]
fn req_scene_048_an_added_instance_comes_with_its_parts_by_their_derived_ids() {
    let before = yard();
    let (mut world, handle) = spawned(&before);
    let mut after = before.clone();
    let instance = EntityData::new("Oak").with_instance("Tree.vscene");
    after.entities.push(instance.clone());

    let edit = SceneEdit::between_with_instances(&before, &after, &sources()).expect("put in");

    let trunk = derived_id(instance.id, &[Uuid::from_u128(0x71)]);
    let crown = derived_id(instance.id, &[Uuid::from_u128(0x72)]);
    let added: Vec<Uuid> = edit.added.iter().map(|entity| entity.id).collect();
    assert_eq!(added, [instance.id, trunk, crown]);
    assert!(edit.added.iter().all(|entity| entity.instance.is_none()));
    assert_eq!(
        SceneSpawner::apply_edit(&mut world, &edit, Some(handle)),
        []
    );
    assert_eq!(name(&world, crown), Some("Crown"));
    let oak = entity(&world, instance.id).expect("the instance");
    let trunk_entity = entity(&world, trunk).expect("the trunk");
    assert_eq!(world.get::<Parent>(trunk_entity).map(|p| p.0), Some(oak));

    let back = SceneEdit::between_with_instances(&after, &before, &sources()).expect("put in");
    assert_eq!(back.removed, [instance.id, trunk, crown]);
    assert_eq!(
        SceneSpawner::apply_edit(&mut world, &back, Some(handle)),
        []
    );
    assert_eq!(
        (name(&world, instance.id), name(&world, crown)),
        (None, None)
    );
}

#[test]
fn req_scene_048_what_cannot_be_added_is_a_warning() {
    let before = yard();
    let (mut world, handle) = spawned(&before);
    let orphan = EntityData::new("Orphan").with_parent(Uuid::from_u128(404));
    let under = EntityData::new("Under the orphan").with_parent(orphan.id);
    let twice = before.entities[2].clone();
    let edit = SceneEdit {
        scene: before.id,
        added: vec![orphan.clone(), under.clone(), twice.clone()],
        ..SceneEdit::default()
    };

    let warnings = SceneSpawner::apply_edit(&mut world, &edit, Some(handle));

    let problems: Vec<(Uuid, EditProblem)> = warnings
        .into_iter()
        .map(|warning| (warning.entity, warning.problem))
        .collect();
    assert_eq!(
        problems,
        [
            (
                orphan.id,
                EditProblem::ParentNotInWorld(Uuid::from_u128(404))
            ),
            (under.id, EditProblem::ParentNotInWorld(orphan.id)),
            (twice.id, EditProblem::InWorld),
        ]
    );
    assert_eq!(world.entity_count(), 3, "nothing is added");

    let without = SceneSpawner::apply_edit(&mut world, &edit, None);
    assert!(without
        .iter()
        .all(|warning| warning.problem == EditProblem::SceneNotInWorld));
    assert!(without[0].to_string().contains("scene of Play"));
}

#[test]
fn req_scene_048_the_edit_with_entities_is_written_as_json() {
    let added = EntityData::with_id(Uuid::from_u128(3), "Crate");
    let edit = SceneEdit {
        scene: Uuid::from_u128(1),
        removed: vec![Uuid::from_u128(2)],
        added: vec![added],
        ..SceneEdit::default()
    };
    let text = serde_json::to_string(&edit).expect("written");
    assert!(
        text.starts_with(
            r#"{"scene":"00000000-0000-0000-0000-000000000001","removed":["00000000-0000-0000-0000-000000000002"],"added":[{"id":"00000000-0000-0000-0000-000000000003","name":"Crate","#
        ),
        "{text}"
    );
    assert_eq!(serde_json::from_str::<SceneEdit>(&text).ok(), Some(edit));
}
