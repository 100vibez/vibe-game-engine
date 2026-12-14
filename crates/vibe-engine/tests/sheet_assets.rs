//! A sheet and its picture as assets: loading, waiting, failing, uses, packs and scene files
//! (REQ-ASSET-027, and criterion 7 of REQ-RND-050).

mod asset_files;
mod sheet_files;

use std::io::Cursor;
use std::time::Duration;

use asset_files::*;
use serde_json::json;
use sheet_files::*;
use uuid::Uuid;
use vibe_engine::assets::{build_asset_pack, AssetRoot};
use vibe_engine::prelude::*;
use vibe_engine::scene::{
    ComponentData, EncodedComponent, EntityData, FieldKind, RuntimeScene, SceneDocument,
    SceneError, SceneSources,
};
use vibe_engine::{assets_of_scenes, component_registry, SceneAssetsError};

const NAME: &str = "SpriteAnimation";

fn sheet_state(app: &App, name: &str) -> LoadState {
    let sheets = app.world().resource::<Assets<Sheet>>();
    sheets.load_state(&handle(app, name))
}

fn walker() -> (Sprite, SpriteAnimation) {
    (Sprite::default(), SpriteAnimation::new(HERO, "walk"))
}

// Criterion 4
#[test]
fn req_asset_027_an_entity_waits_for_the_sheet_and_its_picture() {
    let files = sheet_files();
    files.close();
    let mut app = still_app(&files);
    let entity = app.world_mut().spawn(walker());
    app.update();
    assert!(has::<WaitingForAssets>(&app, entity));
    let sheet = app.world().get::<SpriteAnimationAssets>(entity);
    let sheet = sheet.map(SpriteAnimationAssets::sheet);
    assert_eq!(sheet, Some(handle::<Sheet>(&app, HERO)));

    // The picture that only the sheet names stays in the state loading: so does the sheet.
    let picture = slow_picture(&mut app, PICTURE);
    files.open();
    for _ in 0..200 {
        app.update();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(files.reads_of(HERO), 1);
    assert_eq!(sheet_state(&app, HERO), LoadState::Loading);
    assert!(has::<WaitingForAssets>(&app, entity));

    let data = EncodedImage::new(png_of(96, 48)).expect("a picture");
    let mut images = app.world_mut().resource_mut::<Assets<EncodedImage>>();
    images.insert_with_id(picture.id(), data);
    app.update();
    assert_eq!(sheet_state(&app, HERO), LoadState::Loaded);
    assert!(!has::<WaitingForAssets>(&app, entity));
    // What is shown next is there already, so the entity does not wait a second time.
    app.update();
    assert_eq!(sprite(&app, entity).rect, Some(cell(4)));
    let shown = app.world().get::<SpriteAssets>(entity);
    assert_eq!(shown.map(SpriteAssets::picture), Some(picture));
    assert!(!has::<WaitingForAssets>(&app, entity) && !has::<FailedAssets>(&app, entity));
}

// Criteria 2 and 3
#[test]
fn req_asset_027_a_sheet_that_is_wrong_fails_once_with_the_reason() {
    let small = "sprites/small.vsheet";
    let typo = "sprites/typo.vsheet";
    let bytes = "sprites/bytes.vsheet";
    let files = sheet_files();
    files.write("sprites/small.png", png_of(96, 47));
    let text = TEXT.replace(PICTURE, "sprites/small.png");
    files.write(small, text.into_bytes());
    files.write(typo, TEXT.replace("\"sword\"]", "\"swrod\"]").into_bytes());
    files.write(bytes, vec![0xff, 0xfe, 0x00]);
    let mut app = still_app(&files);
    let missing = "sprites/missing.vsheet";
    let reasons = [
        (
            small,
            "reaches out of the picture 'sprites/small.png', 96x47",
        ),
        (
            typo,
            "line 18: the list 'attack', frame 3: no rectangle has",
        ),
        (bytes, "not text"),
        (missing, "no such file"),
    ];
    let entities = reasons.map(|(name, _)| {
        let animation = SpriteAnimation::new(name, "walk");
        app.world_mut().spawn((Sprite::default(), animation))
    });
    settle(&mut app);
    for ((name, reason), entity) in reasons.into_iter().zip(entities) {
        let LoadState::Failed(found) = sheet_state(&app, name) else {
            panic!("{name} did not fail");
        };
        assert!(found.contains(reason), "{name}: {found}");
        assert!(has::<FailedAssets>(&app, entity), "{name}");
        assert!(!has::<WaitingForAssets>(&app, entity), "{name}");
        app.update();
        assert_eq!(files.reads_of(name), 1);
    }
    // The picture of the sheet that failed has no use any more.
    millis(&mut app, 6000);
    assert_eq!(image_state(&app, "sprites/small.png"), LoadState::NotLoaded);
}

/// A sheet whose picture failed is loaded, as a model is, and its sprite is marked when it
/// shows the picture.
#[test]
fn req_asset_027_a_sheet_whose_picture_is_missing_plays_without_it() {
    let files = sheet_files();
    files.write(PICTURE, b"no picture".to_vec());
    let mut app = still_app(&files);
    let entity = app.world_mut().spawn(walker());
    settle(&mut app);
    app.update();
    assert_eq!(sheet_state(&app, HERO), LoadState::Loaded);
    assert_eq!(sprite(&app, entity).rect, Some(cell(4)));
    assert!(has::<FailedAssets>(&app, entity));
}

// Criterion 5
#[test]
fn req_asset_027_a_sheet_keeps_its_picture_and_goes_with_it() {
    let files = sheet_files();
    let mut app = still_app(&files);
    let mut names = app.world_mut().remove_resource().expect("the names");
    let mut holds = app.world_mut().resource_mut::<AssetHolds>();
    let held: Handle<Sheet> = holds.hold(&mut names, HERO);
    app.insert_resource(names);
    settle(&mut app);
    // Nothing shows the picture, and the sheet is held.
    millis(&mut app, 60_000);
    assert_eq!(sheet_state(&app, HERO), LoadState::Loaded);
    assert_eq!(image_state(&app, PICTURE), LoadState::Loaded);

    app.world_mut().resource_mut::<AssetHolds>().end(held);
    app.update();
    millis(&mut app, 4999);
    assert_eq!(image_state(&app, PICTURE), LoadState::Loaded);
    millis(&mut app, 1);
    assert_eq!(sheet_state(&app, HERO), LoadState::NotLoaded);
    assert_eq!(image_state(&app, PICTURE), LoadState::NotLoaded);

    // A sprite that names it later makes both be read again.
    let entity = app.world_mut().spawn(walker());
    settle(&mut app);
    app.update();
    assert_eq!(sprite(&app, entity).rect, Some(cell(4)));
    assert_eq!((files.reads_of(HERO), files.reads_of(PICTURE)), (2, 2));
}

fn scene_with(data: ComponentData) -> SceneDocument {
    let mut scene = SceneDocument::new("Level");
    let sprite = ComponentData::from(json!({ "pixels_per_unit": 16.0 }));
    let hero = EntityData::with_id(Uuid::from_u128(1), "Hero");
    let hero = hero.with_component("Sprite", sprite);
    scene.entities = vec![hero.with_component(NAME, data)];
    scene
}

fn level() -> SceneDocument {
    scene_with(ComponentData::from(
        json!({ "sheet": HERO, "list": "walk" }),
    ))
}

fn sources(scene: SceneDocument) -> SceneSources {
    SceneSources::new(move |_| Ok(scene.clone()))
}

/// Criterion 6: what a pack holds and what "used by" finds both come from this list.
#[test]
fn req_asset_027_the_sheet_and_its_picture_go_into_the_pack_of_a_scene() {
    let files = sheet_files();
    let root = AssetRoot::default();
    let found = assets_of_scenes(&["a.vscene"], &sources(level()), &root, &files.reader());
    let found = found.expect("the assets are found");
    let names: Vec<&str> = found.names().collect();
    assert_eq!(names, [PICTURE, HERO]);
    let by = found.named_by(PICTURE).expect("an entity");
    assert_eq!(by.entity_name, "Hero");

    let (mut pack, mut index) = (Cursor::new(Vec::new()), Vec::new());
    build_asset_pack(&root, &files.reader(), &names, &mut pack, &mut index)
        .expect("the pack is built");
    let mut app = Game::new()
        .scene_document(level())
        .asset_pack_bytes(pack.into_inner(), index)
        .into_app();
    settle(&mut app);
    app.update();
    let world = app.world_mut();
    let mut sprites = world.query::<&Sprite>();
    let shown: Vec<_> = sprites.iter(world).collect();
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].picture.as_deref(), Some(PICTURE));
    assert!(shown[0].rect.is_some());
}

#[test]
fn req_asset_027_the_build_step_names_the_entity_of_a_sheet_that_is_wrong() {
    let files = sheet_files();
    files.write(HERO, TEXT.replace("time = 0.05", "time = 0").into_bytes());
    let root = AssetRoot::default();
    let found = assets_of_scenes(&["a.vscene"], &sources(level()), &root, &files.reader());
    let Err(SceneAssetsError::Asset { name, from, error }) = found else {
        panic!("the sheet is wrong: {found:?}");
    };
    assert_eq!((name.as_str(), from.entity_name.as_str()), (HERO, "Hero"));
    assert!(error.starts_with("line 17: the list 'attack'"), "{error}");
}

/// Every field of the component, none with its default.
fn whole() -> SpriteAnimation {
    let mut animation = SpriteAnimation::new(HERO, "attack").once().with_speed(1.5);
    animation.paused = true;
    animation
}

// REQ-RND-050, criterion 7
#[test]
fn req_rnd_050_a_scene_file_gives_back_what_a_sprite_plays() {
    let data = ComponentData::from_value(&whole()).expect("the component is written");
    let first = scene_with(data).to_json().expect("the scene is written");
    let read = SceneDocument::from_json(&first).expect("the scene is read");
    assert_eq!(read.to_json().expect("the scene is written"), first);

    for (scene, expected) in [
        (read, whole()),
        (level(), SpriteAnimation::new(HERO, "walk")),
    ] {
        let mut app = Game::new().scene_document(scene.clone()).into_app();
        app.update();
        let world = app.world_mut();
        let mut found = world.query::<&SpriteAnimation>();
        assert_eq!(found.iter(world).collect::<Vec<_>>(), [&expected]);

        let built = RuntimeScene::build(&scene, &no_sources(), &component_registry());
        let built = built.expect("the scene is built");
        assert!(built.warnings.is_empty(), "{:?}", built.warnings);
        let components = &built.scene.entities[0].components;
        let data = components.iter().find(|(name, _)| name == NAME);
        let (_, data) = data.expect("the entity has the component");
        assert!(matches!(data, EncodedComponent::Binary(_)), "{data:?}");
    }
}

fn no_sources() -> SceneSources {
    SceneSources::new(|_| Err(SceneError::Io(std::io::ErrorKind::NotFound.into())))
}

// REQ-RND-050, criterion 7
#[test]
fn req_rnd_050_where_a_list_is_does_not_get_into_the_data_of_the_component() {
    let (mut app, entity) = playing(SpriteAnimation::new(HERO, "walk").once());
    let before = SpriteAnimation::new(HERO, "walk").once();
    for length in [150, 1000] {
        millis(&mut app, length);
        assert!(animation(&app, entity).frame().is_some());
        let written = ComponentData::from_value(animation(&app, entity)).expect("written");
        let expected = ComponentData::from_value(&before).expect("written");
        assert_eq!(written.as_json(), expected.as_json());
    }
}

// REQ-RND-050, criterion 7
#[test]
fn req_rnd_050_the_editor_offers_the_sheets_of_the_project() {
    let types = component_registry().component_types();
    let animation = types.get(NAME).expect("the type is described");
    let sheets = FieldKind::asset(&["vsheet"]);
    assert_eq!(animation.kind_of("sheet"), Some(&sheets));
    assert_eq!(animation.default["looped"], json!(true));
    assert!(animation.default.get("playing").is_none());
}
