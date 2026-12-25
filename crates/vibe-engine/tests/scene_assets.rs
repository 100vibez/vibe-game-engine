//! The assets that scenes name, for the build step of a pack (REQ-ASSET-012, criteria 2
//! and 4). The scenes and the files are in memory.

mod asset_files;
mod sheet_files;

use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

use asset_files::*;
use sheet_files::{sheet_files, HERO, PICTURE};
use uuid::Uuid;
use vibe_engine::assets::{AssetRoot, AssetStore, AssetTypeId, NormalGreen, VMeta};
use vibe_engine::prelude::*;
use vibe_engine::scene::{
    derived_id, ComponentData, EntityData, OverrideData, SceneDocument, SceneError, SceneSources,
};
use vibe_engine::{assets_of_scenes, SceneAssets, SceneAssetsError};

const STONE: &str = "textures/stone.png";
const LEVEL: &str = "level.vscene";

fn id(number: u128) -> Uuid {
    Uuid::from_u128(number)
}

fn entity(number: u128, name: &str) -> EntityData {
    EntityData::with_id(id(number), name)
}

fn with<T: serde::Serialize>(entity: EntityData, name: &str, component: &T) -> EntityData {
    let data = ComponentData::from_value(component).expect("the component is written");
    entity.with_component(name, data)
}

fn scene(name: &str, entities: Vec<EntityData>) -> SceneDocument {
    let mut scene = SceneDocument::new(name);
    scene.entities = entities;
    scene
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

/// A level with a model (1), a material with two pictures (2), a sky (3), a cube (4), and
/// an entity that is not enabled and names a picture that does not exist (5).
fn level() -> SceneDocument {
    let mut off = with(entity(5, "Off"), "Material", &textured(MISSING, None));
    off.enabled = false;
    scene(
        "Level",
        vec![
            with(entity(1, "Statue"), "Mesh", &Mesh::asset(MODEL)),
            with(
                entity(2, "Wall"),
                "Material",
                &textured(STONE, Some("./textures//stone.png")),
            ),
            with(entity(3, "Sky"), "Skybox", &sky(DAY)),
            with(entity(4, "Crate"), "Mesh", &Mesh::default()),
            off,
        ],
    )
}

fn found(
    files: &Files,
    scenes: Vec<(&str, SceneDocument)>,
) -> Result<SceneAssets, SceneAssetsError> {
    let sources = sources(scenes);
    assets_of_scenes(&[LEVEL], &sources, &AssetRoot::default(), &files.reader())
}

fn names(assets: &SceneAssets) -> Vec<&str> {
    assets.names().collect()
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

/// Criterion 2: every asset that a component of the scene names, each once, and the
/// picture that the model names as a file of its own. An entity that is not spawned and a
/// mesh that is not a file name nothing.
#[test]
fn req_asset_012_the_assets_that_a_scene_names_are_found() {
    let assets = found(&Files::good(), vec![(LEVEL, level())]).expect("the assets are found");

    assert_eq!(names(&assets), [MODEL, DAY, STONE, WOOD]);
    let by = |name: &str| {
        let from = assets.named_by(name).expect("the name is known");
        (from.scene.as_str(), from.entity, from.entity_name.as_str())
    };
    assert_eq!(by(STONE), (LEVEL, id(2), "Wall"));
    assert_eq!(by("./textures//stone.png"), (LEVEL, id(2), "Wall"));
    // The picture of the model comes from the entity that names the model.
    assert_eq!(by(WOOD), (LEVEL, id(1), "Statue"));
    assert!(assets.named_by(MISSING).is_none());
}

/// Criterion 2: the five pictures of a material are all found.
#[test]
fn req_asset_012_every_picture_of_a_material_is_found() {
    let material = Material {
        base_color_texture: Some("a.png".to_owned()),
        metallic_roughness_texture: Some("b.png".to_owned()),
        normal_texture: Some("c.png".to_owned()),
        emissive_texture: Some("d.png".to_owned()),
        ao_texture: Some("e.png".to_owned()),
        ..Default::default()
    };
    let level = scene("Level", vec![with(entity(1, "All"), "Material", &material)]);

    let assets = found(&Files::good(), vec![(LEVEL, level)]).expect("the assets are found");

    assert_eq!(
        names(&assets),
        ["a.png", "b.png", "c.png", "d.png", "e.png"]
    );
}

/// Criterion 2, with REQ-SCENE-018 and 020: the entities of an instance count, with the
/// changes of the instance applied.
#[test]
fn req_asset_012_the_assets_of_an_instance_are_found_with_its_changes() {
    let tree = scene(
        "Tree",
        vec![
            with(
                entity(11, "Trunk"),
                "Material",
                &textured("textures/bark.png", None),
            ),
            with(
                entity(12, "Crown"),
                "Material",
                &textured("textures/leaf.png", None),
            ),
        ],
    );
    let mut change = OverrideData::of(&[id(12)]);
    let red = ComponentData(serde_json::json!({ "base_color_texture": "textures/red.png" }));
    change.set.insert("Material".to_owned(), red);
    let instance = entity(1, "Maple")
        .with_instance("tree.vscene")
        .with_override(change);
    let level = scene("Level", vec![instance]);

    let assets = found(&Files::good(), vec![(LEVEL, level), ("tree.vscene", tree)]);
    let assets = assets.expect("the assets are found");

    assert_eq!(names(&assets), ["textures/bark.png", "textures/red.png"]);
    let from = assets.named_by("textures/red.png").expect("known");
    assert_eq!(
        (from.scene.as_str(), from.entity),
        (LEVEL, derived_id(id(1), &[id(12)]))
    );
}

/// REQ-ASSET-012, criterion 2, with REQ-ASSET-018, criterion 4: a buffer that a model keeps in
/// a file of its own is not an asset of its own. The build step writes it into the form of the
/// model; the picture that the model shows is found.
#[test]
fn req_asset_018_a_buffer_file_of_a_model_is_not_listed() {
    let files = Files::good();
    let mut model: serde_json::Value =
        serde_json::from_str(&triangle("../textures/wood.png")).expect("the model is JSON");
    model["buffers"][0]["uri"] = "data/triangle.bin".into();
    files.write("models/split.gltf", model.to_string().into_bytes());
    let positions: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let mut buffer: Vec<u8> = positions
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    buffer.extend([0u16, 1, 2].iter().flat_map(|index| index.to_le_bytes()));
    buffer.extend([0, 0]);
    files.write("models/data/triangle.bin", buffer);
    let level = scene(
        "Level",
        vec![with(
            entity(1, "Split"),
            "Mesh",
            &Mesh::asset("models/split.gltf"),
        )],
    );

    let assets = found(&files, vec![(LEVEL, level)]).expect("the assets are found");

    assert_eq!(names(&assets), ["models/split.gltf", WOOD]);
}

/// Criterion 4: a model that cannot be read is an error that names the asset, the scene and
/// the entity.
#[test]
fn req_asset_012_a_missing_model_names_the_scene_and_the_entity() {
    let level = scene(
        "Level",
        vec![with(
            entity(7, "Ghost"),
            "Mesh",
            &Mesh::asset("models/ghost.glb"),
        )],
    );

    let failed = found(&Files::good(), vec![(LEVEL, level)]);

    let Err(SceneAssetsError::Asset { name, from, .. }) = &failed else {
        panic!("{failed:?}");
    };
    assert_eq!(name, "models/ghost.glb");
    assert_eq!(
        (from.scene.as_str(), from.entity, from.entity_name.as_str()),
        (LEVEL, id(7), "Ghost")
    );
    let text = failed.expect_err("an error").to_string();
    assert!(text.contains("models/ghost.glb") && text.contains("Ghost") && text.contains(LEVEL));
}

/// Criterion 4: a picture that cannot be read stops the build of the pack with an error
/// that names the asset, the scene and the entity.
#[test]
fn req_asset_012_a_missing_picture_names_the_scene_and_the_entity() {
    let out = folder("missing_picture");
    let (pack, index) = (out.join("game.vpack"), out.join("game.vidx"));
    let files = Files::good();
    let level = scene(
        "Level",
        vec![with(
            entity(8, "Wall"),
            "Material",
            &textured(STONE, Some(MISSING)),
        )],
    );
    let assets = found(&files, vec![(LEVEL, level)]).expect("listing reads no picture");
    let build = |assets: &SceneAssets, more: &[&str]| {
        assets.build_pack_files(&AssetRoot::default(), &files.reader(), more, &pack, &index)
    };

    let failed = build(&assets, &[]);
    let Err(SceneAssetsError::Asset { name, from, .. }) = failed else {
        panic!("{failed:?}");
    };
    assert_eq!(
        (name.as_str(), from.entity, from.scene.as_str()),
        (MISSING, id(8), LEVEL)
    );

    assert!(!pack.exists() && !index.exists());
    fs::remove_dir_all(out).expect("the folder is removed");
}

/// Criterion 2 for the list of the game: a model that only the list names comes with the
/// picture that it shows, and a sheet with its picture, as those that a scene names.
#[test]
fn req_asset_012_a_model_and_a_sheet_of_the_list_come_with_their_pictures() {
    let out = folder("list_with_pictures");
    let (pack, index) = (out.join("game.vpack"), out.join("game.vidx"));
    let files = sheet_files();
    files.write("sounds/win.ogg", b"a sound".to_vec());
    let more = ["./models//triangle.gltf", HERO, "sounds/win.ogg"];

    let built = SceneAssets::default().build_pack_files(
        &AssetRoot::default(),
        &files.reader(),
        &more,
        &pack,
        &index,
    );

    let report = built.expect("the pack is built");
    assert_eq!(report.names, [MODEL, "sounds/win.ogg", PICTURE, HERO, WOOD]);
    fs::remove_dir_all(out).expect("the folder is removed");
}

/// Criterion 4 for the list of the game: an asset of the list that cannot be read stops the
/// build with an error that names it and says that the code of the game names it. For a
/// picture of a model of the list, the error names the model too.
#[test]
fn req_asset_012_a_missing_asset_of_the_list_says_that_the_code_names_it() {
    let out = folder("missing_of_the_list");
    let (pack, index) = (out.join("game.vpack"), out.join("game.vidx"));
    let files = Files::good();
    let bare = "models/bare.gltf";
    files.write(bare, triangle("../textures/missing.png").into_bytes());
    let build = |more: &[&str]| {
        let none = SceneAssets::default();
        none.build_pack_files(&AssetRoot::default(), &files.reader(), more, &pack, &index)
    };

    let cases = [
        ("sounds/none.ogg", "sounds/none.ogg"),
        ("models/ghost.glb", "models/ghost.glb"),
        (bare, MISSING),
    ];
    for (listed, missing) in cases {
        let failed = build(&[MODEL, listed]);
        let Err(SceneAssetsError::Named { name, of, .. }) = &failed else {
            panic!("{listed}: {failed:?}");
        };
        assert_eq!((name.as_str(), of.as_str()), (missing, listed));
        let text = failed.expect_err("an error").to_string();
        let says = text.contains(missing) && text.contains(listed);
        assert!(
            says && text.contains("the code of the game names"),
            "{text}"
        );
        assert!(!pack.exists() && !index.exists());
    }
    fs::remove_dir_all(out).expect("the folder is removed");
}

/// REQ-RND-038, criterion 6: the settings of a picture come into the pack of a scene. When
/// they are not valid, the error names the entity that names the picture.
#[test]
fn req_rnd_038_the_settings_of_a_picture_come_into_the_pack_of_its_scene() {
    let out = folder("settings_of_a_picture");
    let (pack, index) = (out.join("game.vpack"), out.join("game.vidx"));
    let settings = format!("{STONE}.vmeta");
    let files = Files::good();
    let wall = with(entity(8, "Wall"), "Material", &textured(WOOD, Some(STONE)));
    let level = scene("Level", vec![wall]);
    let assets = found(&files, vec![(LEVEL, level)]).expect("the assets are found");
    let build = || {
        let no_more: &[&str] = &[];
        assets.build_pack_files(
            &AssetRoot::default(),
            &files.reader(),
            no_more,
            &pack,
            &index,
        )
    };

    let mut vmeta = VMeta::generate(STONE, AssetTypeId::Texture2D);
    vmeta.import.normal_green = Some(NormalGreen::Down);
    let json = vmeta.to_json().expect("the metadata is written");
    files.write(&settings, json.into_bytes());
    let report = build().expect("the pack is built");
    assert_eq!(report.names, [STONE, settings.as_str(), WOOD]);

    files.write(&settings, b"not JSON".to_vec());
    let failed = build();
    let Err(SceneAssetsError::Asset { name, from, .. }) = failed else {
        panic!("{failed:?}");
    };
    assert_eq!((name, from.entity), (settings, id(8)));
    fs::remove_dir_all(out).expect("the folder is removed");
}

/// A scene that cannot be read is an error that names the scene.
#[test]
fn req_asset_012_a_scene_that_cannot_be_read_is_named() {
    let failed = found(&Files::good(), Vec::new());

    let Err(SceneAssetsError::Scene { scene, .. }) = failed else {
        panic!("{failed:?}");
    };
    assert_eq!(scene, LEVEL);
}

/// Criteria 1 and 2, with REQ-ASSET-013: the pack that is built from a scene and a list has
/// every asset that the game then asks for when it spawns that scene.
#[test]
fn req_asset_012_a_game_runs_its_scene_from_the_pack_of_that_scene() {
    let out = folder("scene_from_pack");
    let (pack, index) = (out.join("game.vpack"), out.join("game.vidx"));
    let files = Files::good();
    files.write("textures/extra.png", png());
    let assets = found(&files, vec![(LEVEL, level())]).expect("the assets are found");
    let report = assets
        .build_pack_files(
            &AssetRoot::default(),
            &files.reader(),
            &["textures/extra.png"],
            &pack,
            &index,
        )
        .expect("the pack is built");
    assert_eq!(
        report.names,
        [MODEL, DAY, "textures/extra.png", STONE, WOOD]
    );
    assert_eq!(
        AssetStore::open_files(&pack, &index)
            .expect("the pack opens")
            .len(),
        5
    );

    let mut app = Game::new()
        .asset_pack(&pack, &index)
        .scene_document(level())
        .into_app();
    settle(&mut app);

    let images = app.world().resource::<Assets<EncodedImage>>();
    assert_eq!(images.load_state(&handle(&app, STONE)), LoadState::Loaded);
    assert_eq!(images.load_state(&handle(&app, WOOD)), LoadState::Loaded);
    let failed = app
        .world_mut()
        .query::<&FailedAssets>()
        .iter(app.world())
        .count();
    assert_eq!(failed, 0);
    fs::remove_dir_all(out).expect("the folder is removed");
}

#[test]
fn req_rnd_081_transmission_only_picture_is_required_in_the_pack() {
    use std::io::Cursor;
    use vibe_engine::assets::{build_asset_pack, AssetReader};
    let files = Files::good();
    let mut model: serde_json::Value =
        serde_json::from_str(&triangle("../textures/wood.png")).expect("model");
    model["extensionsUsed"] = serde_json::json!(["KHR_materials_transmission"]);
    model["materials"][0] = serde_json::json!({"extensions":{"KHR_materials_transmission":{
        "transmissionFactor":1,"transmissionTexture":{"index":0}
    }}});
    files.write(MODEL, model.to_string().into_bytes());
    let level = || {
        scene(
            "Level",
            vec![with(entity(1, "Glass"), "Mesh", &Mesh::asset(MODEL))],
        )
    };
    let assets = found(&files, vec![(LEVEL, level())]).expect("assets");
    assert_eq!(names(&assets), [MODEL, WOOD]);
    let root = AssetRoot::default();
    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    build_asset_pack(
        &root,
        &files.reader(),
        &names(&assets),
        &mut pack,
        &mut index,
    )
    .expect("pack");
    let reader = AssetReader::of_pack_bytes(pack.into_inner(), &index, &root).expect("open");
    assert_eq!(
        reader.read(WOOD).expect("read"),
        files.reader().read(WOOD).expect("original")
    );
    model["images"][0]["uri"] = "../textures/missing.png".into();
    files.write(MODEL, model.to_string().into_bytes());
    let assets = found(&files, vec![(LEVEL, level())]).expect("discover missing name");
    let error = build_asset_pack(
        &root,
        &files.reader(),
        &names(&assets),
        &mut Cursor::new(Vec::new()),
        &mut Vec::new(),
    )
    .expect_err("missing map");
    assert!(error.to_string().contains(MISSING), "{error}");
}
