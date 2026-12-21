//! Tests of `SceneSpawner` for REQ-SCENE-001, 004, 005 and 007.

use uuid::Uuid;
use vibe_core::ecs::*;
use vibe_core::{Children, ChildrenIds, Parent, ParentId};
use vibe_scene::{EntityData, EntityIdMap, SceneDocument, SceneError, SceneSpawner, Tags};

fn entity_count(world: &mut World) -> usize {
    world.query::<Entity>().iter(world).count()
}

/// Adds an entity, with a parent or without, and gives its id.
fn add(scene: &mut SceneDocument, name: &str, parent: Option<Uuid>) -> Uuid {
    let mut entity = EntityData::new(name);
    entity.parent = parent;
    scene.add_entity(entity)
}

fn entity_mut<'a>(scene: &'a mut SceneDocument, id: Uuid) -> &'a mut EntityData {
    scene
        .get_entity_mut(id)
        .expect("the entity is in the scene")
}

/// A root with two children, and a grandchild under the first child.
struct Family {
    scene: SceneDocument,
    root: Uuid,
    first: Uuid,
    second: Uuid,
    grandchild: Uuid,
}

fn family() -> Family {
    let mut scene = SceneDocument::new("Family");
    let root = add(&mut scene, "Root", None);
    let first = add(&mut scene, "First", Some(root));
    let second = add(&mut scene, "Second", Some(root));
    let grandchild = add(&mut scene, "Grandchild", Some(first));
    Family {
        scene,
        root,
        first,
        second,
        grandchild,
    }
}

fn spawn(world: &mut World, scene: &SceneDocument) -> EntityIdMap {
    SceneSpawner::spawn(world, scene).expect("the scene spawns");
    world.resource::<EntityIdMap>().clone()
}

// --- REQ-SCENE-001 ---

#[test]
fn req_scene_001_a_dangling_parent_is_an_error_and_spawns_nothing() {
    let mut scene = SceneDocument::new("Test");
    add(&mut scene, "Floor", None);
    let missing = Uuid::new_v4();
    let orphan = add(&mut scene, "Orphan", Some(missing));
    let mut world = World::new();
    world.spawn_empty();

    let error = SceneSpawner::spawn(&mut world, &scene).expect_err("a parent is missing");

    assert_eq!(entity_count(&mut world), 1);
    let SceneError::DanglingParent {
        entity,
        name,
        parent,
    } = &error
    else {
        panic!("expected a dangling parent, got {error:?}");
    };
    assert_eq!(
        (*entity, name.as_str(), *parent),
        (orphan, "Orphan", missing)
    );
    let text = error.to_string();
    assert!(text.contains("Orphan") && text.contains(&orphan.to_string()));
}

#[test]
fn req_scene_001_a_parent_cycle_is_an_error_and_spawns_nothing() {
    let mut scene = SceneDocument::new("Test");
    add(&mut scene, "Floor", None);
    let a = add(&mut scene, "A", None);
    let b = add(&mut scene, "B", Some(a));
    let c = add(&mut scene, "C", Some(b));
    entity_mut(&mut scene, a).parent = Some(c);
    let mut world = World::new();

    let error = SceneSpawner::spawn(&mut world, &scene).expect_err("the parents form a cycle");

    assert_eq!(entity_count(&mut world), 0);
    let SceneError::ParentCycle { entity, name } = &error else {
        panic!("expected a parent cycle, got {error:?}");
    };
    assert_eq!((*entity, name.as_str()), (a, "A"));
    let text = error.to_string();
    assert!(text.contains("'A'") && text.contains(&a.to_string()));
}

#[test]
fn req_scene_001_an_entity_that_is_its_own_parent_is_an_error() {
    let mut scene = SceneDocument::new("Test");
    let own = add(&mut scene, "Own", None);
    entity_mut(&mut scene, own).parent = Some(own);
    let mut world = World::new();

    let error = SceneSpawner::spawn(&mut world, &scene).expect_err("an entity is its own parent");

    assert_eq!(entity_count(&mut world), 0);
    assert!(matches!(error, SceneError::ParentCycle { entity, .. } if entity == own));
}

#[test]
fn req_scene_001_an_id_that_is_used_twice_is_an_error_and_spawns_nothing() {
    let mut scene = SceneDocument::new("Test");
    let id = add(&mut scene, "Original", None);
    scene.add_entity(EntityData::with_id(id, "Copy"));
    let mut world = World::new();

    let error = SceneSpawner::spawn(&mut world, &scene).expect_err("an id is used twice");

    assert_eq!(entity_count(&mut world), 0);
    let SceneError::DuplicateEntity { entity, name } = &error else {
        panic!("expected a duplicate entity, got {error:?}");
    };
    assert_eq!((*entity, name.as_str()), (id, "Copy"));
}

#[test]
fn req_scene_001_a_disabled_entity_is_validated_too() {
    let mut scene = SceneDocument::new("Test");
    let orphan = add(&mut scene, "Orphan", Some(Uuid::new_v4()));
    entity_mut(&mut scene, orphan).enabled = false;
    let mut world = World::new();

    let result = SceneSpawner::spawn(&mut world, &scene);

    assert!(matches!(result, Err(SceneError::DanglingParent { .. })));
}

#[test]
fn req_scene_001_a_deep_hierarchy_is_valid() {
    let mut scene = SceneDocument::new("Test");
    let mut parent = None;
    for depth in 0..2000 {
        parent = Some(add(&mut scene, &format!("Level {depth}"), parent));
    }
    let mut world = World::new();

    let ids = spawn(&mut world, &scene);

    assert_eq!(ids.len(), 2000);
}

// --- REQ-SCENE-004 ---

#[test]
fn req_scene_004_a_disabled_entity_is_not_spawned() {
    let mut scene = SceneDocument::new("Test");
    let shown = add(&mut scene, "Shown", None);
    let hidden = add(&mut scene, "Hidden", None);
    entity_mut(&mut scene, hidden).enabled = false;
    let mut world = World::new();

    let ids = spawn(&mut world, &scene);

    assert_eq!(entity_count(&mut world), 1);
    assert!(ids.get_entity(shown).is_some());
    assert!(ids.get_entity(hidden).is_none());
    assert_eq!(ids.len(), 1);
}

#[test]
fn req_scene_004_the_descendants_of_a_disabled_entity_are_not_spawned() {
    let Family {
        mut scene,
        root,
        first,
        second,
        grandchild,
    } = family();
    entity_mut(&mut scene, first).enabled = false;
    let mut world = World::new();

    let ids = spawn(&mut world, &scene);

    assert_eq!(entity_count(&mut world), 2);
    assert!(ids.get_entity(root).is_some() && ids.get_entity(second).is_some());
    assert!(ids.get_entity(first).is_none() && ids.get_entity(grandchild).is_none());
}

#[test]
fn req_scene_004_a_child_written_before_its_disabled_parent_is_not_spawned() {
    let mut scene = SceneDocument::new("Test");
    let parent = Uuid::new_v4();
    let child = add(&mut scene, "Child", Some(parent));
    let mut hidden = EntityData::with_id(parent, "Parent");
    hidden.enabled = false;
    scene.add_entity(hidden);
    let mut world = World::new();

    let ids = spawn(&mut world, &scene);

    assert_eq!(entity_count(&mut world), 0);
    assert!(ids.get_entity(child).is_none());
}

#[test]
fn req_scene_004_an_entity_without_the_field_is_spawned() {
    let json = r#"{
        "format_version": 3,
        "id": "00000000-0000-0000-0000-000000000001",
        "name": "Test",
        "entities": [
            { "id": "00000000-0000-0000-0000-000000000002", "name": "Plain" }
        ]
    }"#;
    let scene = SceneDocument::from_json(json).expect("the scene is read");
    let mut world = World::new();

    let ids = spawn(&mut world, &scene);

    assert_eq!(entity_count(&mut world), 1);
    assert!(ids.get_entity(scene.entities[0].id).is_some());
}

#[test]
fn req_scene_004_no_spawned_entity_refers_to_one_that_was_not_spawned() {
    let Family {
        mut scene,
        root,
        first,
        second,
        ..
    } = family();
    entity_mut(&mut scene, first).enabled = false;
    let mut world = World::new();

    let ids = spawn(&mut world, &scene);

    let root_entity = ids.get_entity(root).expect("the root is spawned");
    let second_entity = ids.get_entity(second).expect("the second child is spawned");
    let children = world.get::<Children>(root_entity).expect("children");
    assert_eq!(
        children.iter().copied().collect::<Vec<_>>(),
        [second_entity]
    );
    assert_eq!(
        world.get::<ChildrenIds>(root_entity).expect("ids").0,
        [second]
    );
    for (parent, children) in world
        .query::<(Option<&Parent>, Option<&Children>)>()
        .iter(&world)
    {
        let named = parent.map(|p| p.0).into_iter();
        let named = named.chain(children.into_iter().flat_map(|c| c.iter().copied()));
        for entity in named {
            assert!(ids.get_id(entity).is_some());
        }
    }
}

// --- REQ-SCENE-005 ---

fn tagged(scene: &mut SceneDocument, name: &str, tags: &[&str]) -> Uuid {
    let id = add(scene, name, None);
    entity_mut(scene, id).tags = tags.iter().map(ToString::to_string).collect();
    id
}

#[test]
fn req_scene_005_a_spawned_entity_reports_its_tags_in_the_order_of_the_scene() {
    let mut scene = SceneDocument::new("Test");
    let id = tagged(&mut scene, "Dragon", &["enemy", "boss"]);
    let mut world = World::new();

    let ids = spawn(&mut world, &scene);

    let entity = ids.get_entity(id).expect("spawned");
    let tags = world.get::<Tags>(entity).expect("tags");
    assert!(tags.has("enemy") && tags.has("boss"));
    assert!(!tags.has("friend") && !tags.has("Enemy") && !tags.has(""));
    assert_eq!(tags.iter().collect::<Vec<_>>(), ["enemy", "boss"]);
    assert_eq!(tags.len(), 2);
}

#[test]
fn req_scene_005_an_entity_without_tags_reports_none() {
    let mut scene = SceneDocument::new("Test");
    let id = add(&mut scene, "Rock", None);
    let mut world = World::new();

    let ids = spawn(&mut world, &scene);

    let entity = ids.get_entity(id).expect("spawned");
    let tags = world.get::<Tags>(entity);
    assert!(tags.is_none_or(|tags| tags.is_empty() && !tags.has("enemy")));
}

#[test]
fn req_scene_005_a_query_by_tag_finds_exactly_the_tagged_entities() {
    let mut scene = SceneDocument::new("Test");
    let dragon = tagged(&mut scene, "Dragon", &["enemy", "boss"]);
    let goblin = tagged(&mut scene, "Goblin", &["enemy"]);
    tagged(&mut scene, "Merchant", &["friend"]);
    add(&mut scene, "Rock", None);
    let mut world = World::new();

    let ids = spawn(&mut world, &scene);

    let mut found: Vec<Entity> = world
        .query::<(Entity, &Tags)>()
        .iter(&world)
        .filter(|(_, tags)| tags.has("enemy"))
        .map(|(entity, _)| entity)
        .collect();
    found.sort();
    let mut expected = [dragon, goblin].map(|id| ids.get_entity(id).expect("spawned"));
    expected.sort();
    assert_eq!(found, expected);
}

#[test]
fn req_scene_005_update_entity_replaces_the_tags() {
    let mut scene = SceneDocument::new("Test");
    let id = tagged(&mut scene, "Dragon", &["enemy", "boss"]);
    let mut world = World::new();
    let ids = spawn(&mut world, &scene);
    let entity = ids.get_entity(id).expect("spawned");

    entity_mut(&mut scene, id).tags = vec!["friend".to_string()];
    let data = scene.get_entity(id).expect("the entity is in the scene");
    SceneSpawner::update_entity(&mut world, entity, data).expect("the entity is updated");

    let tags = world.get::<Tags>(entity).expect("tags");
    assert_eq!(tags.iter().collect::<Vec<_>>(), ["friend"]);

    entity_mut(&mut scene, id).tags.clear();
    let data = scene.get_entity(id).expect("the entity is in the scene");
    SceneSpawner::update_entity(&mut world, entity, data).expect("the entity is updated");

    assert!(world.get::<Tags>(entity).is_none_or(Tags::is_empty));
}

// --- REQ-SCENE-007 ---

#[test]
fn req_scene_007_children_ids_holds_the_children_in_the_order_of_the_document() {
    let family = family();
    let mut world = World::new();

    let ids = spawn(&mut world, &family.scene);

    let children_of = |id: Uuid| {
        let entity = ids.get_entity(id).expect("spawned");
        world.get::<ChildrenIds>(entity).expect("ids").0.clone()
    };
    assert_eq!(children_of(family.root), [family.first, family.second]);
    assert_eq!(children_of(family.first), [family.grandchild]);
    assert!(children_of(family.second).is_empty());
    assert!(children_of(family.grandchild).is_empty());
}

#[test]
fn req_scene_007_children_written_before_their_parent_keep_the_order_of_the_document() {
    let mut scene = SceneDocument::new("Test");
    let parent = Uuid::new_v4();
    let first = add(&mut scene, "First", Some(parent));
    scene.add_entity(EntityData::with_id(parent, "Parent"));
    let second = add(&mut scene, "Second", Some(parent));
    let mut world = World::new();

    let ids = spawn(&mut world, &scene);

    let entity = ids.get_entity(parent).expect("spawned");
    assert_eq!(
        world.get::<ChildrenIds>(entity).expect("ids").0,
        [first, second]
    );
}

#[test]
fn req_scene_007_the_ids_agree_with_the_entity_handles() {
    let family = family();
    let mut world = World::new();

    let ids = spawn(&mut world, &family.scene);

    let mut query = world.query::<(&ParentId, &ChildrenIds, Option<&Parent>, Option<&Children>)>();
    let mut seen = 0;
    for (parent_id, children_ids, parent, children) in query.iter(&world) {
        seen += 1;
        let by_id: Vec<Entity> = children_ids
            .0
            .iter()
            .map(|id| ids.get_entity(*id).expect("a child is spawned"))
            .collect();
        let by_handle = children
            .map(|c| c.iter().copied().collect::<Vec<_>>())
            .unwrap_or_default();
        assert_eq!(by_id, by_handle);
        let parent_by_id = parent_id.get().and_then(|id| ids.get_entity(id));
        assert_eq!(parent_id.get().is_none(), parent.is_none());
        assert_eq!(parent_by_id, parent.map(|p| p.0));
    }
    assert_eq!(seen, 4);
}
