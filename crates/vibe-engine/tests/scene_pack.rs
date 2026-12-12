//! The build step that writes runtime scenes into a pack (REQ-SCENE-026, second part). The
//! scenes are in memory.

use std::collections::HashMap;
use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_engine::assets::{guid_of_name, AssetReader, AssetRoot, AssetStore, AssetTypeId};
use vibe_engine::scene::{
    ComponentData, ComponentRegistry, EncodedComponent, EntityData, RuntimeScene, SceneDocument,
    SceneError, SceneSources, SpawnProblem,
};
use vibe_engine::{
    build_scene_pack, build_scene_pack_files, component_registry, ScenePackError, ScenePackReport,
    ScenePackSettings, SCENE_STAMP_NAME,
};

const ONE: &str = "levels/one.vscene";
const TWO: &str = "levels/two.vscene";
const TREE: &str = "props/tree.vscene";

/// A component type of a game.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Health {
    current: u32,
}
vibe_engine::component!(Health);

/// The registry of a game: the types of the engine and its own.
fn registry() -> ComponentRegistry {
    let mut registry = component_registry();
    registry.register::<Health>("Health");
    registry
}

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

fn entity(number: u128, name: &str) -> EntityData {
    EntityData::with_id(id(number), name)
}

fn with(entity: EntityData, name: &str, data: Value) -> EntityData {
    entity.with_component(name, ComponentData::from(data))
}

fn scene(name: &str, entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new(name);
    scene.id = id(1000);
    scene.entities = entities;
    scene
}

/// The scenes of a small game: a level with a hero and an instance of a tree, a second
/// level with a body, and the tree.
fn scenes() -> Vec<(&'static str, SceneDocument)> {
    let hero = with(entity(1, "Hero"), "Health", json!({ "current": 80 }));
    let maple = entity(2, "Maple").with_instance(TREE);
    let floor = with(entity(1, "Floor"), "RigidBody", json!("Static"));
    let trunk = with(entity(11, "Trunk"), "Health", json!({ "current": 5 }));
    vec![
        (ONE, scene("One", vec![hero, maple])),
        (TWO, scene("Two", vec![floor])),
        (TREE, scene("Tree", vec![trunk])),
    ]
}

/// Sources from memory. A path that is not listed is a file that is not found.
fn sources(scenes: Vec<(&str, SceneDocument)>) -> SceneSources {
    let scenes: HashMap<String, SceneDocument> = scenes
        .into_iter()
        .map(|(path, scene)| (path.to_owned(), scene))
        .collect();
    SceneSources::new(move |path| {
        let found = scenes.get(path).cloned();
        found.ok_or_else(|| SceneError::Io(std::io::ErrorKind::NotFound.into()))
    })
}

type Packed = Result<(ScenePackReport, Vec<u8>, Vec<u8>), ScenePackError>;

/// Builds a pack in memory: the report, the bytes of the pack and of the index.
fn packed(names: &[&str], scenes: Vec<(&str, SceneDocument)>, strict: bool) -> Packed {
    let settings = ScenePackSettings {
        warnings_are_errors: strict,
        ..Default::default()
    };
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let sources = sources(scenes);
    let report = build_scene_pack(
        names,
        &sources,
        &registry(),
        settings,
        &mut pack,
        &mut index,
    )?;
    Ok((report, pack.into_inner(), index))
}

/// The runtime scene that the pack has under a name.
fn from_pack(pack: &[u8], index: &[u8], name: &str) -> RuntimeScene {
    let reader = AssetReader::of_pack_bytes(pack.to_vec(), index, &AssetRoot::new(""))
        .expect("the pack opens");
    let bytes = reader.read(name).expect("the pack has the scene");
    RuntimeScene::from_bytes(&bytes).expect("the bytes are a runtime scene")
}

/// A scene with a component that is not registered.
fn with_a_warning() -> SceneDocument {
    scene("Odd", vec![with(entity(1, "Bird"), "Wings", json!({}))])
}

/// A folder on the disk for one test, empty.
fn folder(test: &str) -> PathBuf {
    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(test);
    if folder.exists() {
        fs::remove_dir_all(&folder).expect("the old folder is removed");
    }
    fs::create_dir_all(&folder).expect("the folder is made");
    folder
}

/// Criteria 1 and 2: the pack has one runtime scene for each name, under the name of its
/// text scene, and it is the runtime scene that is built from that text scene.
#[test]
fn req_scene_026_the_pack_has_a_runtime_scene_under_each_name() {
    let (report, pack, index) = packed(&[TWO, ONE], scenes(), false).expect("the pack is built");

    let names: Vec<&str> = report
        .scenes
        .iter()
        .map(|scene| scene.name.as_str())
        .collect();
    assert_eq!(names, [ONE, TWO]);
    // The pack has the two scenes, and the stamp of REQ-SCENE-029.
    assert_eq!(report.pack.names, [ONE, TWO, SCENE_STAMP_NAME]);
    let documents: HashMap<_, _> = scenes().into_iter().collect();
    for name in [ONE, TWO] {
        let built = RuntimeScene::build(&documents[name], &sources(scenes()), &registry());
        assert_eq!(
            from_pack(&pack, &index, name),
            built.expect("built").scene,
            "{name}"
        );
    }
    // The instance of the tree is put in: the level has the trunk, and reads no other scene.
    let one = from_pack(&pack, &index, ONE);
    let entities: Vec<&str> = one
        .entities
        .iter()
        .map(|entity| entity.name.as_str())
        .collect();
    assert_eq!(entities, ["Hero", "Maple", "Trunk"]);
    // Another spelling of the name finds the same scene.
    assert_eq!(from_pack(&pack, &index, "./levels//one.vscene"), one);
}

/// Criterion 1: only the scenes that are named are in the pack. A source of an instance is
/// not a scene of its own there. The index says that the entries are scenes.
#[test]
fn req_scene_026_only_the_named_scenes_are_in_the_pack() {
    let (_, pack, index) = packed(&[ONE, TWO, ONE], scenes(), false).expect("the pack is built");

    let store = AssetStore::open(Cursor::new(pack), &index).expect("the pack opens");
    // The two scenes, and the stamp of REQ-SCENE-029, which is not a scene.
    assert_eq!(store.len(), 3);
    let stamp = store.get_entry(&guid_of_name(SCENE_STAMP_NAME));
    let stamp = stamp.expect("the stamp is there");
    assert_ne!(stamp.asset_type, u16::from(AssetTypeId::Scene));
    assert!(!store.contains(&guid_of_name(TREE)));
    for name in [ONE, TWO] {
        let entry = store
            .get_entry(&guid_of_name(name))
            .expect("the scene is there");
        assert_eq!(entry.asset_type, u16::from(AssetTypeId::Scene), "{name}");
    }
}

/// Criterion 9: the function is called with the registry of the game, so a component type
/// of the game and one of the engine are both in the runtime scene in their binary form.
#[test]
fn req_scene_026_the_types_of_the_game_are_built_with_its_registry() {
    let (report, pack, index) = packed(&[ONE, TWO], scenes(), false).expect("the pack is built");

    assert!(report.scenes.iter().all(|scene| scene.warnings.is_empty()));
    assert!(report
        .scenes
        .iter()
        .all(|scene| scene.kept_as_text.is_empty()));
    let binary = |scene: &RuntimeScene, component: &str| {
        let mut all = scene.entities.iter().flat_map(|entity| &entity.components);
        let found = all
            .find(|(name, _)| name == component)
            .expect("the component is there");
        matches!(found.1, EncodedComponent::Binary(_))
    };
    assert!(binary(&from_pack(&pack, &index, ONE), "Health"));
    assert!(binary(&from_pack(&pack, &index, TWO), "RigidBody"));
}

/// Criterion 5: a scene that is not valid, and a name that has no scene, stop the build
/// with the error of the spawner and the name of the scene. The pack that was there stays.
#[test]
fn req_scene_026_a_scene_that_is_not_valid_leaves_the_old_pack() {
    let out = folder("scene_pack_not_valid");
    let (pack, index) = (out.join("scenes.vpack"), out.join("scenes.vidx"));
    let settings = ScenePackSettings::default();
    let build = |names: &[&str], scenes| {
        build_scene_pack_files(
            names,
            &sources(scenes),
            &registry(),
            settings.clone(),
            &pack,
            &index,
        )
    };
    build(&[ONE, TWO], scenes()).expect("the first pack is built");
    let before = (
        fs::read(&pack).expect("pack"),
        fs::read(&index).expect("index"),
    );

    let mut broken = scenes();
    broken[1].1 = scene("Two", vec![entity(1, "A"), entity(1, "B")]);
    let twice = build(&[ONE, TWO], broken);
    let missing = build(&[ONE, "levels/none.vscene"], scenes());

    let Err(ScenePackError::Scene { scene, error }) = &twice else {
        panic!("{twice:?}");
    };
    assert_eq!(scene, TWO);
    assert!(
        matches!(error, SceneError::DuplicateEntity { .. }),
        "{error:?}"
    );
    let text = twice.expect_err("an error").to_string();
    assert!(text.contains(TWO), "{text}");
    assert!(
        matches!(&missing, Err(ScenePackError::Scene { scene, error: SceneError::Io(_) })
            if scene == "levels/none.vscene"),
        "{missing:?}"
    );
    let after = (
        fs::read(&pack).expect("pack"),
        fs::read(&index).expect("index"),
    );
    assert!(after == before, "the old pack is as it was");
    assert_eq!(fs::read_dir(&out).expect("the folder").count(), 2);
    fs::remove_dir_all(out).expect("the folder is removed");
}

/// Criterion 6: the warnings of each scene are returned, and the pack is written.
#[test]
fn req_scene_026_the_warnings_of_each_scene_are_returned() {
    let mut scenes = scenes();
    scenes[1].1 = with_a_warning();

    let (report, pack, index) = packed(&[ONE, TWO], scenes, false).expect("the pack is built");

    assert!(report.scenes[0].warnings.is_empty());
    let [warning] = report.scenes[1].warnings.as_slice() else {
        panic!("{:?}", report.scenes[1].warnings);
    };
    assert_eq!(
        (warning.entity.as_str(), warning.component.as_str()),
        ("Bird", "Wings")
    );
    assert_eq!(warning.problem, SpawnProblem::UnknownComponent);
    // The bird is in the runtime scene, without the component that is not known.
    let bird = &from_pack(&pack, &index, TWO).entities[0];
    assert_eq!((bird.name.as_str(), bird.components.len()), ("Bird", 0));
}

/// Criterion 6: with the setting, a warning stops the build. The error has every scene
/// with a warning and no other, and no pack is written.
#[test]
fn req_scene_026_a_setting_makes_a_warning_an_error() {
    let out = folder("scene_pack_strict");
    let (pack, index) = (out.join("scenes.vpack"), out.join("scenes.vidx"));
    let mut scenes = scenes();
    scenes[1].1 = with_a_warning();
    let strict = ScenePackSettings {
        warnings_are_errors: true,
        ..Default::default()
    };

    let stopped = build_scene_pack_files(
        &[ONE, TWO],
        &sources(scenes),
        &registry(),
        strict,
        &pack,
        &index,
    );

    let Err(ScenePackError::Warnings(with_warnings)) = &stopped else {
        panic!("{stopped:?}");
    };
    let names: Vec<&str> = with_warnings
        .iter()
        .map(|scene| scene.name.as_str())
        .collect();
    assert_eq!(names, [TWO]);
    let text = stopped.expect_err("an error").to_string();
    assert!(
        text.contains(TWO) && text.contains("Bird") && text.contains("Wings"),
        "{text}"
    );
    assert_eq!(fs::read_dir(&out).expect("the folder").count(), 0);
    // Scenes without a warning are built with the setting.
    assert!(packed(&[ONE, TWO], self::scenes(), true).is_ok());
    fs::remove_dir_all(out).expect("the folder is removed");
}

/// Criterion 7: the same scenes give the same pack, whatever the order of the names and
/// however often a name is given. Another scene gives another pack.
#[test]
fn req_scene_026_the_same_scenes_give_the_same_pack() {
    let bytes = |names: &[&str], scenes| {
        let (report, pack, index) = packed(names, scenes, false).expect("the pack is built");
        (pack, index, report.pack.build_id)
    };

    let first = bytes(&[ONE, TWO], scenes());
    let again = bytes(&[ONE, TWO], scenes());
    let other_order = bytes(&[TWO, "./levels/one.vscene", ONE], scenes());
    let mut changed = scenes();
    changed[1].1 = with_a_warning();

    assert!(first == again, "two builds differ");
    assert!(
        first == other_order,
        "the order of the names changes the pack"
    );
    assert!(
        first != bytes(&[ONE, TWO], changed),
        "another scene gives the same pack"
    );
}

/// REQ-ASSET-012, criterion 6: a pack of scenes is written by the function that writes a
/// pack of assets. So a second build of the same scenes writes nothing, and when one scene
/// changed, the other one and the stamp are taken from the pack that was there.
#[test]
fn req_asset_012_a_pack_of_scenes_that_did_not_change_is_not_written() {
    let out = folder("scene_pack_not_written");
    let (pack, index) = (out.join("scenes.vpack"), out.join("scenes.vidx"));
    let build = |scenes| {
        let settings = ScenePackSettings::default();
        let (sources, registry) = (sources(scenes), registry());
        let built =
            build_scene_pack_files(&[ONE, TWO], &sources, &registry, settings, &pack, &index);
        built.expect("the pack is built").pack
    };

    let first = build(scenes());
    let second = build(scenes());
    let mut changed = scenes();
    changed[1].1.name = "Another name".to_owned();
    let third = build(changed);

    assert!(first.written && first.kept.is_empty());
    assert!(!second.written);
    assert_eq!(second.build_id, first.build_id);
    assert!(third.written);
    assert_eq!(third.kept, [ONE, SCENE_STAMP_NAME]);
}
