//! A pack of runtime scenes that was built for other types is refused (REQ-SCENE-029). The
//! scenes and the packs are in memory.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;
use vibe_engine::assets::{build_asset_pack, AssetReader, AssetRoot};
use vibe_engine::ecs::{Entity, World};
use vibe_engine::prelude::{AmbientLight, Mesh};
use vibe_engine::scene::{
    ComponentData, ComponentRegistry, EntityData, RuntimeScene, SceneDocument, SceneError,
    SceneSources, SceneSpawner, SceneStamp, RUNTIME_SCENE_VERSION,
};
use vibe_engine::{
    build_scene_pack, component_registry, PackedSceneError, ScenePack, ScenePackError,
    ScenePackReport, ScenePackSettings, SCENE_STAMP_NAME,
};

const ONE: &str = "levels/one.vscene";
const TWO: &str = "levels/two.vscene";

/// The type that the packs of these tests are built with.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Health {
    current: u32,
    max: u32,
}
vibe_engine::component!(Health);

/// The same name with one more field.
#[derive(Serialize, Deserialize)]
struct HealthMore {
    current: u32,
    max: u32,
    armor: u32,
}
vibe_engine::component!(HealthMore);

/// The same name with one field less.
#[derive(Serialize, Deserialize)]
struct HealthLess {
    current: u32,
}
vibe_engine::component!(HealthLess);

/// The same name with the two fields in the other order.
#[derive(Serialize, Deserialize)]
struct HealthSwapped {
    max: u32,
    current: u32,
}
vibe_engine::component!(HealthSwapped);

/// A type that no scene of these tests uses, in two shapes.
#[derive(Serialize, Deserialize)]
struct Unused {
    a: u32,
}
vibe_engine::component!(Unused);

#[derive(Serialize, Deserialize)]
struct UnusedChanged {
    a: u32,
    b: u32,
}
vibe_engine::component!(UnusedChanged);

fn spawn_health(world: &mut World, entity: Entity, _data: &Value) -> Result<(), String> {
    world.insert(entity, HealthLess { current: 0 });
    Ok(())
}

/// The registry of the engine with what `add` registers.
fn registry(add: impl FnOnce(&mut ComponentRegistry)) -> ComponentRegistry {
    let mut registry = component_registry();
    add(&mut registry);
    registry
}

/// The registry of the game that builds the packs.
fn game() -> ComponentRegistry {
    registry(|registry| registry.register::<Health>("Health"))
}

fn entity(number: u128, name: &str) -> EntityData {
    EntityData::with_id(Uuid::from_u128(number), name)
}

fn with(entity: EntityData, name: &str, data: Value) -> EntityData {
    entity.with_component(name, ComponentData::from(data))
}

fn default_of<T: Default + Serialize>() -> Value {
    serde_json::to_value(T::default()).expect("the default is written as text")
}

/// Two scenes: a hero with a health, a mesh and a setting of the scene, and a floor with a
/// body and a health.
fn scenes() -> HashMap<&'static str, SceneDocument> {
    let health = |current: u32| json!({ "current": current, "max": 100 });
    let hero = with(entity(1, "Hero"), "Health", health(80));
    let hero = with(hero, "Mesh", default_of::<Mesh>());
    let hero = with(hero, "AmbientLight", default_of::<AmbientLight>());
    let floor = with(entity(1, "Floor"), "RigidBody", json!("Static"));
    let floor = with(floor, "Health", health(5));
    let scene = |name: &str, entities| {
        let mut scene = SceneDocument::new(name);
        scene.id = Uuid::from_u128(1000);
        scene.entities = entities;
        scene
    };
    [
        (ONE, scene("One", vec![hero])),
        (TWO, scene("Two", vec![floor])),
    ]
    .into()
}

fn sources() -> SceneSources {
    let scenes = scenes();
    SceneSources::new(move |path| {
        let found = scenes.get(path).cloned();
        found.ok_or_else(|| SceneError::Io(std::io::ErrorKind::NotFound.into()))
    })
}

/// Builds the pack of the two scenes in memory: the report, the pack and the index.
fn packed(registry: &ComponentRegistry) -> (ScenePackReport, Vec<u8>, Vec<u8>) {
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let settings = ScenePackSettings::default();
    let names = [ONE, TWO];
    let report = build_scene_pack(
        &names,
        &sources(),
        registry,
        settings,
        &mut pack,
        &mut index,
    );
    (report.expect("the pack is built"), pack.into_inner(), index)
}

/// A pack with the two scenes of the game and the given bytes as its stamp, as a build
/// step of another version of the engine would write it. `None` leaves the stamp out.
fn pack_with_stamp(stamp: Option<Vec<u8>>) -> (Vec<u8>, Vec<u8>) {
    let (_, pack, index) = packed(&game());
    let built = AssetReader::of_pack_bytes(pack, &index, &AssetRoot::new(""));
    let built = built.expect("the pack opens");
    let mut names = vec![ONE, TWO];
    names.extend(stamp.is_some().then_some(SCENE_STAMP_NAME));
    let reader = AssetReader::new(move |file: &Path| match (&stamp, file.to_str()) {
        (Some(stamp), Some(SCENE_STAMP_NAME)) => Ok(stamp.clone()),
        _ => built.read(file),
    });
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let written = build_asset_pack(&AssetRoot::new(""), &reader, &names, &mut pack, &mut index);
    written.expect("the pack is written");
    (pack.into_inner(), index)
}

/// Why a pack is refused: the text of the stamp error, without the sentence around it.
fn refusal(opened: Result<ScenePack, PackedSceneError>) -> String {
    match opened {
        Err(PackedSceneError::Refused(SceneError::Stamp(differs))) => differs,
        other => panic!("the pack is not refused for its stamp: {other:?}"),
    }
}

/// Criterion 1: the pack carries the stamp: the version of the form, the encoding, and
/// for each component type that a scene uses its name and the names of its fields in order.
#[test]
fn req_scene_029_a_pack_carries_the_stamp_of_what_it_was_built_with() {
    let (report, pack, index) = packed(&game());

    let stamp = &report.stamp;
    assert_eq!(stamp.form_version, RUNTIME_SCENE_VERSION);
    assert_eq!(
        (stamp.encoding.as_str(), stamp.encoding_version),
        ("postcard", 1)
    );
    let types = stamp.types.iter();
    let types: Vec<(&str, Option<Vec<&str>>)> = types
        .map(|one| {
            let fields = one.fields.as_ref();
            let fields = fields.map(|fields| fields.iter().map(String::as_str).collect());
            (one.name.as_str(), fields)
        })
        .collect();
    let expected = [
        // A setting of the scene, and a type that is not a struct with named fields.
        ("AmbientLight", None),
        ("Health", Some(vec!["current", "max"])),
        ("Mesh", Some(vec!["source", "shadow"])),
        ("RigidBody", None),
    ];
    assert_eq!(types, expected);

    // The pack has the stamp as JSON under its name, and gives it when it is opened.
    let reader = AssetReader::of_pack_bytes(pack.clone(), &index, &AssetRoot::new(""));
    let bytes = reader.expect("the pack opens").read(SCENE_STAMP_NAME);
    let text = String::from_utf8(bytes.expect("the pack has the stamp")).expect("text");
    assert!(serde_json::from_str::<Value>(&text).is_ok(), "{text}");
    assert_eq!(SceneStamp::from_json(&text).ok().as_ref(), Some(stamp));
    let opened = ScenePack::open_bytes(pack, &index, &game()).expect("the pack opens");
    assert_eq!(opened.stamp(), stamp);
    // No scene can take the name of the stamp.
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    let settings = ScenePackSettings::default();
    let names = [ONE, SCENE_STAMP_NAME];
    let built = build_scene_pack(&names, &sources(), &game(), settings, &mut pack, &mut index);
    assert!(matches!(built, Err(ScenePackError::ReservedName(_))));
    assert!(pack.into_inner().is_empty() && index.is_empty());
}

/// Criterion 2, the other side: the program that built a pack reads its scenes, and they
/// are the runtime scenes of the text scenes.
#[test]
fn req_scene_029_a_pack_is_read_by_a_program_with_the_same_types() {
    let (_, pack, index) = packed(&game());

    let opened = ScenePack::open_bytes(pack, &index, &game()).expect("the pack opens");

    for name in [ONE, TWO] {
        let built = RuntimeScene::build(&scenes()[name], &sources(), &game());
        let read = opened.scene(name).expect("the scene is read");
        assert_eq!(read, built.expect("built").scene, "{name}");
    }
    let one = opened
        .scene("./levels//one.vscene")
        .expect("another spelling");
    let mut world = World::new();
    world.insert_resource(game());
    let handle = SceneSpawner::spawn_runtime(&mut world, &one).expect("the scene spawns");
    let entities = SceneSpawner::entities(&world, handle).expect("spawned");
    let health = world.get::<Health>(entities[0]);
    assert_eq!(
        health,
        Some(&Health {
            current: 80,
            max: 100
        })
    );
    // A name that the pack does not have.
    let missing = opened.scene("levels/three.vscene");
    let Err(PackedSceneError::Read { name, error }) = &missing else {
        panic!("{missing:?}");
    };
    assert_eq!(name, "levels/three.vscene");
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

/// Criteria 2 and 3: a registry whose type of the same name has one more field, one field
/// less or the fields in another order is refused, as is one that does not have the name.
/// The error names the first thing that differs, and says to build the scenes again.
#[test]
fn req_scene_029_a_registry_with_other_fields_is_refused() {
    let (_, pack, index) = packed(&game());
    let own = |registry: &mut ComponentRegistry| {
        registry.register_spawner::<HealthLess, _>("Health", spawn_health);
    };
    let cases: [(ComponentRegistry, &str); 5] = [
        (
            registry(|registry| registry.register::<HealthMore>("Health")),
            "the component 'Health' has the field 'armor' in this program and not in the scenes",
        ),
        (
            registry(|registry| registry.register::<HealthLess>("Health")),
            "the component 'Health' has the field 'max' in the scenes and not in this program",
        ),
        (
            registry(|registry| registry.register::<HealthSwapped>("Health")),
            "the component 'Health' has 'current' as field 1 in the scenes and 'max' in this \
             program",
        ),
        (
            component_registry(),
            "the scenes use the component 'Health', and this program has no type of that name",
        ),
        (
            registry(own),
            "the component 'Health' has named fields in the scenes and none in this program",
        ),
    ];

    for (registry, differs) in cases {
        let opened = ScenePack::open_bytes(pack.clone(), &index, &registry);

        let error = opened
            .as_ref()
            .expect_err("the pack is refused")
            .to_string();
        assert!(error.contains(differs), "{error}");
        assert!(error.ends_with("Build the scenes again"), "{error}");
        assert_eq!(refusal(opened), differs);
    }
}

/// Criterion 4: a type that the registry has and no scene uses does not change the stamp,
/// so it does not change the pack, and a pack is read when such a type has changed.
#[test]
fn req_scene_029_a_type_that_no_scene_uses_does_not_change_the_stamp() {
    let with_unused = registry(|registry| {
        registry.register::<Health>("Health");
        registry.register::<Unused>("Unused");
    });
    let changed = registry(|registry| {
        registry.register::<Health>("Health");
        registry.register::<UnusedChanged>("Unused");
    });
    let (report, pack, index) = packed(&with_unused);

    assert_eq!(report.stamp, packed(&game()).0.stamp);
    assert_eq!((&pack, &index), (&packed(&game()).1, &packed(&game()).2));
    for registry in [game(), changed] {
        let opened = ScenePack::open_bytes(pack.clone(), &index, &registry);
        assert!(opened.is_ok(), "{opened:?}");
    }
}

/// Criteria 1, 3 and 5: a pack with another version of the form or another encoding, a
/// pack without a stamp and a pack whose stamp is not one are refused. No scene is read.
#[test]
fn req_scene_029_a_pack_of_another_form_or_without_a_stamp_is_refused() {
    let stamp = packed(&game()).0.stamp;
    let open = |stamp: Option<Vec<u8>>| {
        let (pack, index) = pack_with_stamp(stamp);
        ScenePack::open_bytes(pack, &index, &game())
    };
    let written = |stamp: &SceneStamp| Some(stamp.to_json().expect("written").into_bytes());
    assert!(
        open(written(&stamp)).is_ok(),
        "the stamp of the game is taken"
    );

    let older = SceneStamp {
        form_version: RUNTIME_SCENE_VERSION - 1,
        ..stamp.clone()
    };
    let differs = format!(
        "the version of the runtime form is {} in the scenes and {RUNTIME_SCENE_VERSION} in \
         this program",
        RUNTIME_SCENE_VERSION - 1
    );
    assert_eq!(refusal(open(written(&older))), differs);
    let other = SceneStamp {
        encoding: "bitcode".to_owned(),
        encoding_version: 7,
        ..stamp
    };
    let differs = "the encoding is 'bitcode' 7 in the scenes and 'postcard' 1 in this program";
    assert_eq!(refusal(open(written(&other))), differs);
    let not_one = refusal(open(Some(b"{ \"form\": 1 }".to_vec())));
    assert!(not_one.starts_with("the stamp is not read"), "{not_one}");

    let without = open(None);
    let Err(PackedSceneError::Read { name, error }) = &without else {
        panic!("{without:?}");
    };
    assert_eq!(name, SCENE_STAMP_NAME);
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}

/// What a pack gives: `None` when it is not opened or a scene is not read.
fn read_all(pack: Vec<u8>, index: &[u8]) -> Option<(SceneStamp, RuntimeScene, RuntimeScene)> {
    let opened = ScenePack::open_bytes(pack, index, &game()).ok()?;
    let (one, two) = (opened.scene(ONE).ok()?, opened.scene(TWO).ok()?);
    Some((opened.stamp().clone(), one, two))
}

/// Criterion 6: a pack that is cut short or changed is an error and not a wrong world.
/// Every byte of the pack and of the index is changed in turn, and the pack is cut at every
/// length: what is read is the scenes of the pack as it was written, or nothing.
#[test]
fn req_scene_029_a_pack_that_is_cut_short_or_changed_is_an_error() {
    let (_, pack, index) = packed(&game());
    let whole = read_all(pack.clone(), &index).expect("the pack is read");
    let mut refused = 0;
    let mut check = |pack: Vec<u8>, index: &[u8], what: String| match read_all(pack, index) {
        Some(read) => assert_eq!(read, whole, "{what} gives another world"),
        None => refused += 1,
    };

    for place in 0..pack.len() {
        let mut changed = pack.clone();
        changed[place] ^= 0xff;
        check(changed, &index, format!("byte {place} of the pack changed"));
        check(
            pack[..place].to_vec(),
            &index,
            format!("the pack cut at {place}"),
        );
    }
    for place in 0..index.len() {
        let mut changed = index.clone();
        changed[place] ^= 0xff;
        check(
            pack.clone(),
            &changed,
            format!("byte {place} of the index changed"),
        );
        check(
            pack.clone(),
            &index[..place],
            format!("the index cut at {place}"),
        );
    }

    let tries = 2 * (pack.len() + index.len());
    println!("{refused} of {tries} changed packs were refused; the others gave the same scenes");
    assert!(
        refused * 10 >= tries * 9,
        "{refused} of {tries} were refused"
    );
}
