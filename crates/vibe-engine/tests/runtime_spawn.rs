//! A runtime scene gives the same world as its text scene (REQ-SCENE-028).

mod both_ways;
mod runtime_instances;
mod runtime_scenes;

use both_ways::*;
use runtime_scenes::*;
use serde_json::json;
use vibe_engine::component_registry;
use vibe_engine::ecs::World;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::Tint;
use vibe_engine::scene::{
    derived_id, EncodedComponent, EntityIdMap, InScene, RuntimeEntity, RuntimeScene,
    SceneBuilderExt, SceneDocument, SceneError, SceneHandle, SceneSources, SceneSpawner,
    SpawnProblem, SpawnWarning,
};

fn built(scene: &SceneDocument) -> RuntimeScene {
    let built = RuntimeScene::build(scene, &sources(), &registry());
    built.expect("the scene is built").scene
}

fn index(scene: &RuntimeScene, name: &str) -> usize {
    let mut entities = scene.entities.iter();
    let found = entities.position(|entity| entity.name == name);
    found.expect("the runtime scene has the entity")
}

fn of<'a>(scene: &'a mut RuntimeScene, name: &str) -> &'a mut RuntimeEntity {
    let at = index(scene, name);
    &mut scene.entities[at]
}

/// How many entities of the spawn are alive.
fn alive(world: &World, handle: SceneHandle) -> usize {
    let entities = SceneSpawner::entities(world, handle);
    entities.expect("the scene is spawned").len()
}

fn problems(warnings: &[SpawnWarning]) -> Vec<(&str, &str, &SpawnProblem)> {
    let all = warnings.iter();
    all.map(|w| (w.entity.as_str(), w.component.as_str(), &w.problem))
        .collect()
}

/// Criterion 1: a runtime scene is spawned with a handle. The entities carry it, are found
/// by their ids, and are removed by it; another spawn of the world stays.
#[test]
fn req_scene_028_a_runtime_scene_is_spawned_with_a_handle() {
    let scene = built(&level());
    let mut world = World::new();
    world.insert_resource(registry());
    let other = SceneSpawner::spawn(&mut world, &lit()).expect("a text scene spawns");

    let handle = SceneSpawner::spawn_runtime(&mut world, &scene).expect("the scene spawns");

    let entities = SceneSpawner::entities(&world, handle).expect("the scene is spawned");
    assert_eq!(entities.len(), scene.entities.len());
    assert_eq!(entities.len(), 15);
    for (entity, data) in entities.iter().zip(&scene.entities) {
        assert_eq!(
            world.get::<InScene>(*entity).map(|scene| scene.0),
            Some(handle)
        );
        let ids = world.resource::<EntityIdMap>();
        assert_eq!(ids.get_entity(data.id), Some(*entity), "{}", data.name);
    }
    // The ids are in the world, so the same scene is not spawned a second time.
    let again = SceneSpawner::spawn_runtime_reporting(&mut world, &scene);
    assert!(
        matches!(again, Err(SceneError::IdInWorld { .. })),
        "{again:?}"
    );
    assert_eq!(alive(&world, handle), 15);

    SceneSpawner::despawn(&mut world, handle).expect("the spawn is removed");
    assert!(entities.iter().all(|entity| !world.contains(*entity)));
    assert!(SceneSpawner::entities(&world, handle).is_err());
    assert_eq!(alive(&world, other), 1);
    SceneSpawner::spawn_runtime(&mut world, &scene).expect("it spawns after the removal");
}

/// Criteria 2, 3 and 7: a scene with instances inside instances, changes, references, a
/// hierarchy, tags and entities that are not enabled gives the same world both ways.
#[test]
fn req_scene_028_both_ways_give_the_same_world() {
    let ways = assert_same(&level(), &sources, &registry(), &writers());

    let runtime = seen(&ways.runtime, ways.runtime_handle, &writers());
    let names: Vec<&str> = runtime.iter().map(|entity| entity.name.as_str()).collect();
    let maple = ["Maple", "Crown", "Trunk", "Bough", "Wood", "Golden leaf"];
    let oak = ["Oak", "Crown", "Trunk", "Bough", "Wood"];
    let expected = [&["Board", "Ground"][..], &maple, &oak, &["Camera", "Sun"]].concat();
    assert_eq!(names, expected);
    // What the comparison went through, so that it did not compare nothing.
    let ground = &runtime[1];
    assert_eq!(ground.tags, ["ground"]);
    assert_eq!(ground.children.0, [id(3), id(4)]);
    assert_eq!(
        ground.children,
        (ground.children.1.clone(), ground.children.1.clone())
    );
    let wood = &runtime[6];
    assert_eq!(
        wood.components["Health"],
        json!({ "current": 1, "max": 100 })
    );
    // A reference holds the entity of its own world that has the id.
    let leaf = &runtime[7];
    assert_eq!(leaf.components["Door"]["switch"], json!(wood.id));
    assert_eq!(leaf.components["Door"]["holds"], json!(wood.id));
    assert_eq!(leaf.parent, (Some(wood.id), Some(wood.id)));
    // Both forms of a component are in the scene: bytes, and text for a type whose bytes
    // do not give it back.
    assert!(!ways.built.kept_as_text.is_empty());
    let all = ways.built.scene.entities.iter();
    let mut data = all.flat_map(|entity| entity.components.iter().map(|(_, data)| data));
    assert!(data.any(|data| matches!(data, EncodedComponent::Binary(_))));
    // A type with a function of its own is carried as text, and the function reads it.
    let camera = &runtime[13];
    assert_eq!(
        camera.components["Speed"],
        json!({ "bits": 10.0_f32.to_bits() })
    );
    let carried = &ways.built.scene.entities[13].components;
    let speed = carried.iter().find(|(name, _)| name == "Speed");
    assert!(matches!(speed, Some((_, EncodedComponent::Text(_)))));
    // The runtime world was given no sources: nothing else was read to spawn it.
    assert!(ways.runtime.get_resource::<SceneSources>().is_none());
}

/// Criterion 4: the settings of a scene are read the same both ways, with the same
/// warnings. A setting of an entity of an instance is carried and is not read.
#[test]
fn req_scene_028_the_settings_are_read_the_same_both_ways() {
    let scene = with_settings();
    let ways = assert_same(&scene, &sources, &registry(), &writers());

    let (read, warnings) = settings_of_runtime(&ways.built.scene);
    assert_eq!(read.len(), 3, "{read:?}");
    assert!(
        read[0].contains("intensity: 0.4") && read[0].ends_with("None"),
        "{read:?}"
    );
    assert!(read[1].contains("Some(AmbientLight") && read[1].ends_with("None"));
    assert!(read[2].ends_with("None None"), "{read:?}");
    assert_eq!(
        problems(&warnings),
        [
            (
                "Sky",
                "AmbientLight",
                &SpawnProblem::UnknownField("extra".to_owned())
            ),
            ("Second sky", "FogSettings", problems(&warnings)[1].2),
        ]
    );
    assert!(matches!(warnings[1].problem, SpawnProblem::InvalidData(_)));
    let lamp = &ways.built.scene.entities[index(&ways.built.scene, "Lamp")];
    assert_eq!(lamp.source_ids, [id(4), id(31)]);
    assert!(lamp
        .components
        .iter()
        .any(|(name, _)| name == "AmbientLight"));
    // A setting is not a component: no warning of the spawn is about one.
    assert_eq!(ways.runtime_warnings, []);
}

/// Criterion 6: a component that the build step gave a warning for is missing both ways,
/// and the rest of its entity is there.
#[test]
fn req_scene_028_a_component_with_a_warning_is_missing_both_ways() {
    let ways = assert_same(&warned(), &sources, &registry(), &writers());

    let invalid = |warning: &&SpawnWarning| matches!(warning.problem, SpawnProblem::InvalidData(_));
    let built = &ways.built.warnings;
    assert_eq!(built.len(), 5, "{built:?}");
    assert_eq!(built.iter().filter(invalid).count(), 2);
    let runtime = seen(&ways.runtime, ways.runtime_handle, &writers());
    let bird: Vec<&str> = runtime[0].components.keys().map(String::as_str).collect();
    assert_eq!(bird, ["Label"]);
    assert_eq!(runtime[0].components["Label"], json!({ "text": "hi" }));
    // The build step has reported them. The spawn reports again only the field of a
    // component that is carried as text, which it reads as the text spawner does.
    assert_eq!(
        problems(&ways.runtime_warnings),
        [(
            "Sign",
            "Label",
            &SpawnProblem::UnknownField("size".to_owned())
        )]
    );
}

/// Criterion 7: every scene file of the repository gives the same world both ways.
#[test]
fn req_scene_028_every_scene_file_of_the_repository_is_the_same_both_ways() {
    let files = repository_scenes();
    let names: Vec<_> = files
        .iter()
        .filter_map(|path| path.file_name()?.to_str())
        .collect();
    assert!(
        names.contains(&"main.vscene") && names.contains(&"test.vscene"),
        "{names:?}"
    );

    for file in &files {
        let scene = SceneDocument::load(file).expect("the scene file is read");
        let ways = assert_same(
            &scene,
            &SceneSources::files,
            &component_registry(),
            &engine_writers(),
        );
        let spawned = SceneSpawner::entities(&ways.runtime, ways.runtime_handle);
        assert!(
            spawned.is_ok_and(|entities| !entities.is_empty()),
            "{file:?}"
        );
    }
}

/// REQ-RND-172, criterion 8: no scene file of the repository has a `Tint`, so this one is written.
#[test]
fn req_rnd_172_a_scene_file_holds_a_tint_both_ways() {
    let tint = Tint::new(Vec3::new(0.125, 0.625, 1.5));
    let mut scene = SceneDocument::new("tinted");
    let cube = scene.spawn("cube").mesh_cube();
    let _ = cube.component("Tint", &tint).build();
    let file = std::env::temp_dir().join(format!("vibe-{}-tint.vscene", std::process::id()));
    scene.save(&file).expect("the scene file is written");
    let read = SceneDocument::load(&file);
    std::fs::remove_file(&file).expect("the file was there");

    let read = read.expect("the scene file is read");
    let ways = assert_same(
        &read,
        &SceneSources::files,
        &component_registry(),
        &engine_writers(),
    );
    for mut world in [ways.text, ways.runtime] {
        let mut tints = world.query::<&Tint>();
        let tints: Vec<Tint> = tints.iter(&world).copied().collect();
        assert_eq!(tints, [tint]);
    }
}

/// The comparison of the scene files has a writer for every component of the engine, not only
/// for those that the scene files have now, each of the type registered under its name, and
/// none for a name the engine does not know or for a name twice.
#[test]
fn req_scene_028_the_comparison_writes_every_component_of_the_engine() {
    let registry = component_registry();
    let writers = engine_writers();
    let written: Vec<&str> = writers.iter().map(|(name, _)| *name).collect();
    let components = registry.registered_names();
    let mut unwritten: Vec<&str> = components
        .filter(|name| !registry.is_setting(name) && !written.contains(name))
        .collect();
    unwritten.sort_unstable();

    assert!(unwritten.is_empty(), "no writer for {unwritten:?}");
    assert_eq!(writer_problems(&registry, &writers), Vec::<String>::new());
}

/// The check of the writers: a writer of another type than the one registered under its name,
/// which would compare nothing, and a second writer of one name, which would hide the first.
#[test]
fn req_scene_028_the_comparison_refuses_a_wrong_type_and_a_name_twice() {
    let registry = component_registry();
    let mut wrong = engine_writers();
    let menu = wrong.iter_mut().find(|(name, _)| *name == "Menu");
    menu.expect("a writer of menus").1 = Writer::text::<vibe_engine::renderer::Sprite>();
    let mut twice = engine_writers();
    twice.push(("Menu", Writer::text::<vibe_engine::ui::Menu>()));

    let problems = writer_problems(&registry, &wrong);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].starts_with("'Menu' is written from "),
        "{problems:?}"
    );
    assert!(
        problems[0].ends_with("Sprite, another type"),
        "{problems:?}"
    );
    assert_eq!(writer_problems(&registry, &twice), ["'Menu' twice"]);
    let scene = SceneDocument::load(end_scene()).expect("the scene file is read");
    for writers in [wrong, twice] {
        let compared = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            assert_same(&scene, &SceneSources::files, &registry, &writers);
        }));
        assert!(
            compared.is_err(),
            "the comparison passed with wrong writers"
        );
    }
}

/// The scene file of the end of the demo, which has a menu.
fn end_scene() -> std::path::PathBuf {
    let files = repository_scenes().into_iter();
    let mut end = files.filter(|path| path.ends_with("demo/project/Content/Scenes/End.vscene"));
    end.next().expect("the scene file of the end of the demo")
}

/// The comparison itself: one changed value in a built scene makes it fail.
#[test]
fn req_scene_028_the_comparison_sees_one_changed_value() {
    let ways = assert_same(&level(), &sources, &registry(), &writers());
    let text = seen(&ways.text, ways.text_handle, &writers());
    let differs = |change: &dyn Fn(&mut RuntimeScene)| {
        let mut scene = ways.built.scene.clone();
        change(&mut scene);
        let (world, handle, _) = spawn_runtime(&scene, &registry());
        seen(&world, handle, &writers()) != text
    };
    let weaker = registry()
        .encode("Health", &health(2))
        .expect("encoded")
        .data;

    assert!(!differs(&|_| {}), "the same scene differs");
    assert!(differs(&|scene| scene.entities[0].name.push('!')), "a name");
    assert!(
        differs(&|scene| scene.entities[1].tags.push("new".to_owned())),
        "a tag"
    );
    assert!(
        differs(&|scene| {
            let x = &mut scene.entities[2].transform.position.x;
            *x = f32::from_bits(x.to_bits() + 1);
        }),
        "one bit of a transform"
    );
    assert!(
        differs(&|scene| {
            let (oak, camera) = (index(scene, "Oak"), index(scene, "Camera"));
            scene.entities.swap(oak, camera);
        }),
        "the order of two children"
    );
    assert!(
        differs(&|scene| of(scene, "Camera").parent = None),
        "a parent"
    );
    assert!(
        differs(&|scene| of(scene, "Ground").components.clear()),
        "a component that is gone"
    );
    assert!(
        differs(&|scene| of(scene, "Wood").components[0].1 = weaker.clone()),
        "a value of a component"
    );
}

/// A runtime scene is checked as a text scene is before anything is spawned.
#[test]
fn req_scene_028_a_runtime_scene_that_is_not_valid_spawns_nothing() {
    let good = built(&level());
    let spawn = |change: &dyn Fn(&mut RuntimeScene)| {
        let mut scene = good.clone();
        change(&mut scene);
        let mut world = World::new();
        let spawned = SceneSpawner::spawn_runtime_with(&mut world, &scene, &registry());
        assert!(
            world.get_resource::<EntityIdMap>().is_none(),
            "something was spawned"
        );
        assert_eq!(world.entity_count(), 0, "something was spawned");
        spawned.expect_err("the scene is not valid")
    };

    let twice = spawn(&|scene| scene.entities.push(scene.entities[0].clone()));
    let no_parent = spawn(&|scene| scene.entities[0].parent = Some(id(404)));
    let circle = spawn(&|scene| {
        let (ground, camera) = (index(scene, "Ground"), index(scene, "Camera"));
        scene.entities[ground].parent = Some(scene.entities[camera].id);
    });

    assert!(
        matches!(twice, SceneError::DuplicateEntity { .. }),
        "{twice:?}"
    );
    assert!(
        matches!(no_parent, SceneError::DanglingParent { .. }),
        "{no_parent:?}"
    );
    assert!(
        matches!(circle, SceneError::ParentCycle { .. }),
        "{circle:?}"
    );
}

/// For criterion 5, which is open: an entity of an instance carries the ids on the way to
/// it, and they give its id by the rule of derived ids.
#[test]
fn req_scene_028_an_entity_of_an_instance_carries_the_ids_on_its_way() {
    let level = level();
    let scene = built(&level);

    for entity in &scene.entities {
        match entity.source_ids.as_slice() {
            [] => assert!(level.entities.iter().any(|own| own.id == entity.id)),
            [instance, rest @ ..] => assert_eq!(derived_id(*instance, rest), entity.id),
        }
    }
    // The wood of the maple: the maple, the bough inside its tree, the wood of the branch.
    let wood = &scene.entities[index(&scene, "Wood")];
    assert_eq!(wood.source_ids, [id(2), id(12), id(21)]);
    assert!(scene.entities[index(&scene, "Maple")].source_ids.is_empty());
}

/// The middle one of the times of `runs` calls, in milliseconds.
fn middle_ms(runs: usize, mut work: impl FnMut()) -> f64 {
    let mut times: Vec<f64> = Vec::with_capacity(runs);
    for _ in 0..runs {
        let start = std::time::Instant::now();
        work();
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    times[runs / 2]
}

/// The measurement that the notes of REQ-SCENE-028 ask for. It sets no limit. Run it with
/// `cargo test --release -p vibe-engine --test runtime_spawn -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn req_scene_028_time_to_load_a_scene_both_ways() {
    let registry = registry();
    for materials in [false, true] {
        let scene = many(200, materials);
        let text = scene.to_json().expect("the scene is written as text");
        let built = RuntimeScene::build(&scene, &sources(), &registry).expect("built");
        let bytes = built
            .scene
            .to_bytes()
            .expect("the runtime scene is written");
        let build = middle_ms(5, || {
            RuntimeScene::build(&scene, &sources(), &registry).expect("built");
        });
        let from_text = middle_ms(21, || {
            let scene = SceneDocument::from_json(&text).expect("the text is read");
            let spawned = SceneSpawner::spawn_with(&mut World::new(), &scene, &registry);
            spawned.expect("the text scene spawns");
        });
        let from_bytes = middle_ms(21, || {
            let scene = RuntimeScene::from_bytes(&bytes).expect("the bytes are read");
            let spawned = SceneSpawner::spawn_runtime_with(&mut World::new(), &scene, &registry);
            spawned.expect("the runtime scene spawns");
        });
        println!(
            "2000 entities, materials {materials}: text {} bytes in {from_text:.2} ms, \
             runtime {} bytes in {from_bytes:.2} ms, {} components carried as text, \
             built in {build:.2} ms",
            text.len(),
            bytes.len(),
            built.kept_as_text.len()
        );
    }
}
