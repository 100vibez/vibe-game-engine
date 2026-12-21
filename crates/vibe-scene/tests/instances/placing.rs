//! The entities of a source are put under their instance (REQ-SCENE-018).

use super::*;
use vibe_scene::{InstanceData, Tags, SCENE_FORMAT_VERSION};

const FOREST: &str = r#"{
    "format_version": 3,
    "id": "00000000-0000-0000-0000-0000000000f0",
    "name": "Forest",
    "entities": [
        { "id": "00000000-0000-0000-0000-000000000001", "name": "Ground" },
        {
            "id": "00000000-0000-0000-0000-000000000002",
            "name": "First tree",
            "parent": "00000000-0000-0000-0000-000000000001",
            "instance": { "scene": "tree.vscene" },
            "transform": { "position": [4.0, 0.0, 2.0] },
            "components": { "Health": { "points": 9 } },
            "tags": ["plant"]
        }
    ]
}"#;

fn forest() -> SceneDocument {
    SceneDocument::from_json(FOREST).expect("the forest is read")
}

fn pair(name: &str, parent: Option<&str>) -> (String, Option<String>) {
    (name.to_owned(), parent.map(str::to_owned))
}

/// Criteria 1 and 8: an entity has the field `instance` with the path of a scene, and
/// reading and writing keeps it as it was written: no entity of the source is copied in.
#[test]
fn req_scene_018_an_instance_is_read_and_written_as_it_is() {
    let forest = forest();
    let instance = InstanceData {
        scene: TREE.to_owned(),
        overrides: Vec::new(),
    };
    assert_eq!(forest.entities[0].instance, None);
    assert_eq!(forest.entities[1].instance, Some(instance.clone()));
    assert!(forest.has_instances());

    let written = forest.to_json().expect("the forest is written");
    assert!(written.contains(r#""scene": "tree.vscene""#), "{written}");
    let again = SceneDocument::from_json(&written).expect("the text is read");
    assert_eq!(again.entities.len(), 2);
    assert_eq!(again.entities[1].instance, Some(instance));
    // An entity without the field is written without it.
    assert_eq!(written.matches("\"instance\"").count(), 1);
}

/// Criteria 2 and 3: the instance is spawned with its own name, transform, tags and
/// components. An entity of the source without a parent is a child of the instance, the
/// others keep their parents, and each has the components that the source gives it.
#[test]
fn req_scene_018_the_entities_of_the_source_are_under_the_instance() {
    let mut world = world(vec![(TREE, tree())]);
    SceneSpawner::spawn(&mut world, &forest()).expect("the forest spawns");

    let expected = vec![
        pair("Crown", Some("Trunk")),
        pair("First tree", Some("Ground")),
        pair("Ground", None),
        pair("Trunk", Some("First tree")),
    ];
    assert_eq!(names(&mut world), expected);

    let instance = entity_of(&world, id(2));
    let position = world
        .get::<Transform>(instance)
        .map(|at| at.position.to_array());
    assert_eq!(position, Some([4.0, 0.0, 2.0]));
    assert_eq!(world.get::<Health>(instance), Some(&Health { points: 9 }));
    let tags = world.get::<Tags>(instance).expect("the instance has tags");
    assert!(tags.has("plant"));

    // The source alone gives the same components to its entities.
    let mut alone = self::world(no_scenes());
    SceneSpawner::spawn(&mut alone, &tree()).expect("the tree spawns");
    let health = |world: &mut World, name: &str| {
        let seen = seen(world);
        let found = seen.iter().find(|seen| seen.name == name);
        found.expect("the entity is spawned").health
    };
    for name in ["Trunk", "Crown"] {
        assert_eq!(health(&mut world, name), health(&mut alone, name), "{name}");
    }
    assert_eq!(health(&mut world, "Trunk"), Some(3));
}

/// Criteria 4 and 5: two instances of one source give two sets of entities, and a source
/// with instances of its own is put in by the same rules, here three levels deep.
#[test]
fn req_scene_018_instances_are_put_in_many_times_and_to_any_depth() {
    let grove = scene(
        "Grove",
        vec![
            entity(21, "Left tree").with_instance(TREE),
            entity(22, "Right tree").with_instance(TREE),
        ],
    );
    let park = scene(
        "Park",
        vec![
            entity(31, "Gate"),
            entity(32, "Grove")
                .with_parent(id(31))
                .with_instance("grove.vscene"),
        ],
    );
    let town = scene("Town", vec![entity(1, "Park").with_instance("park.vscene")]);
    let mut world = world(vec![
        (TREE, tree()),
        ("grove.vscene", grove),
        ("park.vscene", park),
    ]);
    SceneSpawner::spawn(&mut world, &town).expect("the town spawns");

    let expected = vec![
        pair("Crown", Some("Trunk")),
        pair("Crown", Some("Trunk")),
        pair("Gate", Some("Park")),
        pair("Grove", Some("Gate")),
        pair("Left tree", Some("Grove")),
        pair("Park", None),
        pair("Right tree", Some("Grove")),
        pair("Trunk", Some("Left tree")),
        pair("Trunk", Some("Right tree")),
    ];
    assert_eq!(names(&mut world), expected);
}

/// Spawns a scene that has to be refused, and checks that nothing is spawned.
fn refusal(scenes: Vec<(&str, SceneDocument)>, scene: &SceneDocument) -> SceneError {
    let mut world = world(scenes);
    let error = SceneSpawner::spawn(&mut world, scene).expect_err("the scene is refused");
    assert_eq!(count(&mut world), 0, "nothing is spawned");
    error
}

/// Criterion 6: a source that cannot be read. Nothing is spawned, and the error names the
/// instance and the path.
#[test]
fn req_scene_018_a_source_that_is_missing_stops_the_spawn() {
    let missing = refusal(no_scenes(), &forest());
    let text = missing.to_string();
    assert!(text.contains("First tree") && text.contains(TREE), "{text}");
    let SceneError::Instance {
        entity: instance,
        name,
        scene: path,
        error,
    } = missing
    else {
        panic!("expected the error of an instance, got {text}");
    };
    assert_eq!(
        (instance, name.as_str(), path.as_str()),
        (id(2), "First tree", TREE)
    );
    assert!(matches!(*error, SceneError::Io(_)));
}

/// Criterion 6: a source that is not a valid scene, deep in another source. Nothing is
/// spawned, and the error names each instance on the way and the path.
#[test]
fn req_scene_018_a_source_that_is_not_valid_stops_the_spawn() {
    let broken = scene("Broken", vec![entity(41, "Orphan").with_parent(id(49))]);
    let outer = scene(
        "Outer",
        vec![entity(51, "Inner").with_instance("broken.vscene")],
    );
    let top = scene(
        "Top",
        vec![entity(1, "Outer").with_instance("outer.vscene")],
    );
    let scenes = vec![("outer.vscene", outer), ("broken.vscene", broken)];

    let SceneError::Instance { name, error, .. } = refusal(scenes, &top) else {
        panic!("expected the error of an instance");
    };
    assert_eq!(name, "Outer");
    let SceneError::Instance {
        name,
        scene: path,
        error,
        ..
    } = *error
    else {
        panic!("expected the error of the inner instance");
    };
    assert_eq!((name.as_str(), path.as_str()), ("Inner", "broken.vscene"));
    assert!(matches!(*error, SceneError::DanglingParent { .. }));
}

/// Criterion 7: without sources in the world, the path is read as a file. With sources in
/// the world, those are used.
#[test]
#[cfg_attr(
    miri,
    ignore = "makes a folder and reads files, which Miri does not allow"
)]
fn req_scene_018_the_default_source_is_a_file_and_the_caller_can_replace_it() {
    let folder = std::env::temp_dir().join(format!("vibe-instances-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("the folder is made");
    let file = folder.join("tree.vscene");
    tree().save(&file).expect("the tree is written");
    let path = file.to_str().expect("a path in UTF-8");
    let garden = scene("Garden", vec![entity(1, "Tree").with_instance(path)]);

    let mut from_files = World::new();
    SceneSpawner::spawn(&mut from_files, &garden).expect("the source is read from its file");
    assert_eq!(count(&mut from_files), 3);
    std::fs::remove_dir_all(&folder).expect("the folder is removed");

    let mut gone = World::new();
    let error = SceneSpawner::spawn(&mut gone, &garden).expect_err("the file is gone");
    assert!(matches!(error, SceneError::Instance { .. }), "{error}");

    let bush = scene("Bush", vec![entity(61, "Bush")]);
    let mut replaced = World::new();
    replaced.insert_resource(SceneSources::new(move |_| Ok(bush.clone())));
    SceneSpawner::spawn(&mut replaced, &garden).expect("the source of the caller is used");
    assert_eq!(
        names(&mut replaced),
        [pair("Bush", Some("Tree")), pair("Tree", None)]
    );
}

/// Criterion 9: a document is turned into one that has no instance and that spawns the
/// same world.
#[test]
fn req_scene_018_a_document_without_instances_spawns_the_same_world() {
    let scenes = || vec![(TREE, tree())];
    let flat = forest()
        .without_instances(&sources(scenes()))
        .expect("the instances are put in");
    assert!(!flat.has_instances());
    assert_eq!(flat.entities.len(), 4);
    assert_eq!((flat.id, flat.name.as_str()), (forest().id, "Forest"));

    let mut with_instances = world(scenes());
    SceneSpawner::spawn(&mut with_instances, &forest()).expect("the forest spawns");
    // No sources: the flat document needs none.
    let mut without = world(no_scenes());
    SceneSpawner::spawn(&mut without, &flat).expect("the flat forest spawns");
    assert_eq!(seen(&mut with_instances), seen(&mut without));
    assert_eq!(seen(&mut without).len(), 4);
}

/// Criterion 10: the engine writes version 2, also for a file of version 1, which is read
/// with no change to its meaning.
#[test]
fn req_scene_018_instances_use_the_current_format() {
    let written = forest().to_json().expect("the forest is written");
    assert!(
        written.contains(&format!(r#""format_version": {SCENE_FORMAT_VERSION}"#)),
        "{written}"
    );

    let old = r#"{
        "format_version": 1,
        "id": "00000000-0000-0000-0000-0000000000f1",
        "name": "Old",
        "entities": [
            { "id": "00000000-0000-0000-0000-000000000001", "name": "Ground" },
            {
                "id": "00000000-0000-0000-0000-000000000002",
                "name": "Stone",
                "parent": "00000000-0000-0000-0000-000000000001"
            }
        ]
    }"#;
    assert!(SceneDocument::from_json(old).is_err());
    let migrated = old.replace(r#""format_version": 1"#, r#""format_version": 3"#);
    let old = SceneDocument::from_json(&migrated).expect("the updated file is read");
    assert!(!old.has_instances());
    let mut world = world(no_scenes());
    SceneSpawner::spawn(&mut world, &old).expect("the old scene spawns");
    assert_eq!(
        names(&mut world),
        [pair("Ground", None), pair("Stone", Some("Ground"))]
    );
    let written = old.to_json().expect("the old scene is written");
    assert!(
        written.contains(&format!(r#""format_version": {SCENE_FORMAT_VERSION}"#)),
        "{written}"
    );
}

/// Criterion 11: the rules of REQ-SCENE-001 hold for the scene with its instances put in.
#[test]
fn req_scene_018_the_scene_is_checked_with_its_instances_put_in() {
    let refusal = |scene: &SceneDocument| {
        let mut world = world(vec![(TREE, tree())]);
        let error = SceneSpawner::check(&world, scene).expect_err("the check refuses");
        let spawn = SceneSpawner::spawn(&mut world, scene).expect_err("the spawn refuses");
        assert_eq!(error.to_string(), spawn.to_string());
        assert_eq!(count(&mut world), 0, "nothing is spawned");
        error
    };

    // An entity of the scene has the id that an entity of the instance gets.
    let taken = vibe_scene::derived_id(id(2), &[id(11)]);
    let mut twice = forest();
    twice.entities.push(EntityData::with_id(taken, "Same id"));
    assert!(
        matches!(refusal(&twice), SceneError::DuplicateEntity { entity, .. } if entity == taken)
    );

    let mut dangling = forest();
    dangling
        .entities
        .push(entity(7, "Orphan").with_parent(id(8)));
    assert!(matches!(
        refusal(&dangling),
        SceneError::DanglingParent { .. }
    ));

    // The instance is under an entity that is under the instance.
    let mut cycle = forest();
    cycle.entities[0].parent = Some(id(2));
    assert!(matches!(refusal(&cycle), SceneError::ParentCycle { .. }));

    // An entity of the scene can be a child of an entity of an instance.
    let mut nest = forest();
    nest.entities.push(entity(7, "Nest").with_parent(taken));
    let mut world = world(vec![(TREE, tree())]);
    SceneSpawner::spawn(&mut world, &nest).expect("the scene spawns");
    assert!(names(&mut world).contains(&pair("Nest", Some("Trunk"))));
}
