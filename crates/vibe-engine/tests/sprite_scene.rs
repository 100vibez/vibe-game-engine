//! A sprite in a scene file, and its picture in the assets of a scene (REQ-RND-044,
//! criterion 8).

mod asset_files;

use asset_files::*;
use serde_json::json;
use uuid::Uuid;
use vibe_engine::assets::AssetRoot;
use vibe_engine::prelude::*;
use vibe_engine::scene::{
    ComponentData, EncodedComponent, EntityData, RuntimeScene, SceneDocument, SceneError,
    SceneSources,
};
use vibe_engine::{assets_of_scenes, component_registry};

const NAME: &str = "Sprite";
const PICTURE: &str = "sprites/hero.png";

/// A sprite in which no field has its default value.
fn sprite() -> Sprite {
    Sprite {
        picture: Some(PICTURE.to_owned()),
        rect: Some(PictureRect::new(32, 8, 16, 24)),
        pixels_per_unit: 16.0,
        anchor: [0.5, 1.0],
        color: [0.1, 0.2, 3.0, 0.4],
        mirror_x: true,
        mirror_y: true,
        facing: SpriteFacing::CameraUpright,
        visible: false,
    }
}

fn scene_with(data: ComponentData) -> SceneDocument {
    let mut scene = SceneDocument::new("Sprite");
    let entity = EntityData::with_id(Uuid::from_u128(1), "Hero");
    scene.entities = vec![entity.with_component(NAME, data)];
    scene
}

fn scene() -> SceneDocument {
    scene_with(ComponentData::from_value(&sprite()).expect("the component is written"))
}

/// The sprites that a game has after it spawned a scene.
fn spawned(scene: SceneDocument) -> Vec<Sprite> {
    let mut app = Game::new().scene_document(scene).into_app();
    app.update();
    let world = app.world_mut();
    let mut sprites = world.query::<&Sprite>();
    sprites.iter(world).cloned().collect()
}

#[test]
fn req_rnd_044_a_scene_file_gives_the_sprite_back() {
    let first = scene().to_json().expect("the scene is written");
    let read = SceneDocument::from_json(&first).expect("the scene is read");
    let second = read.to_json().expect("the scene is written");

    assert_eq!(first, second);
    assert_eq!(spawned(read), [sprite()]);
}

#[test]
fn req_rnd_044_a_field_that_a_scene_leaves_out_has_its_default() {
    let short = json!({ "picture": PICTURE, "pixels_per_unit": 16.0 });
    let expected = Sprite::new(PICTURE).with_pixels_per_unit(16.0);
    assert_eq!(spawned(scene_with(ComponentData::from(short))), [expected]);
}

/// The build step writes the component as bytes, with every field set and with none.
#[test]
fn req_rnd_044_a_runtime_scene_has_the_sprite_as_bytes() {
    let none = SceneSources::new(|_| Err(SceneError::Io(std::io::ErrorKind::NotFound.into())));
    for scene in [scene(), scene_with(ComponentData::from(json!({})))] {
        let built = RuntimeScene::build(&scene, &none, &component_registry());
        let built = built.expect("the scene is built");
        assert!(built.warnings.is_empty(), "{:?}", built.warnings);
        let components = &built.scene.entities[0].components;
        let sprite = components.iter().find(|(name, _)| name == NAME);
        let (_, data) = sprite.expect("the entity has the sprite");
        assert!(matches!(data, EncodedComponent::Binary(_)), "{data:?}");
    }
}

/// What a pack holds and what "used by" finds both come from this list.
#[test]
fn req_rnd_044_the_picture_of_a_sprite_is_an_asset_of_its_scene() {
    let level = scene();
    let sources = SceneSources::new(move |_| Ok(level.clone()));
    let reader = Files::good().reader();
    let assets = assets_of_scenes(&["level.vscene"], &sources, &AssetRoot::default(), &reader);
    let assets = assets.expect("the assets are found");
    assert_eq!(assets.names().collect::<Vec<_>>(), [PICTURE]);
}

/// The picture is loaded as other assets are: the entity waits for it, and one that is missing
/// is marked and does not stop the game.
#[test]
fn req_rnd_044_the_picture_of_a_sprite_is_an_asset_of_its_entity() {
    let files = Files::good();
    files.write(PICTURE, png());
    files.close();
    let mut app = app(&files);
    let good = app.world_mut().spawn(Sprite::new(PICTURE));
    let missing = app.world_mut().spawn(Sprite::new("sprites/missing.png"));
    let plain = app.world_mut().spawn(Sprite::default());

    app.update();
    assert!(has::<WaitingForAssets>(&app, good));
    files.open();
    settle(&mut app);

    let picture = handle::<EncodedImage>(&app, PICTURE);
    let of_entity = app.world().get::<SpriteAssets>(good);
    assert_eq!(of_entity.map(SpriteAssets::picture), Some(picture));
    let pictures = app.world().resource::<Assets<EncodedImage>>();
    assert!(pictures.get(&picture).is_some());
    assert!(!has::<WaitingForAssets>(&app, good) && !has::<FailedAssets>(&app, good));
    assert!(has::<FailedAssets>(&app, missing));
    assert!(!has::<SpriteAssets>(&app, plain));

    // It follows the name, and goes with it.
    let world = app.world_mut();
    world.get_mut::<Sprite>(good).expect("the sprite").picture = None;
    settle(&mut app);
    assert!(!has::<SpriteAssets>(&app, good));
}
