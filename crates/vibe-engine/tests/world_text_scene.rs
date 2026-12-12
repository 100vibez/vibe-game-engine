//! A text in the world in a scene file, and its font in the assets of a scene
//! (REQ-TEXT-006).

mod asset_files;

use asset_files::*;
use serde_json::json;
use uuid::Uuid;
use vibe_engine::assets::AssetRoot;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{TextOutline, TextShadow};
use vibe_engine::scene::{
    ComponentData, EncodedComponent, EntityData, RuntimeScene, SceneDocument, SceneError,
    SceneSources,
};
use vibe_engine::{assets_of_scenes, component_registry};

const NAME: &str = "TextInWorld";
const FONT: &str = "fonts/label.ttf";
const FONT_BYTES: &[u8] = include_bytes!("../../vibe-editor/assets/fonts/Inter-Regular.ttf");

/// A text in which no field has its default value.
fn text() -> TextInWorld {
    TextInWorld {
        text: "Γειά σου\n\"Harbour\" 10".to_string(),
        look: TextLook {
            font: Some(FONT.to_string()),
            size: 31.5,
            color: [0.1, 0.2, 0.3, 0.4],
            align: TextAlign::Justified,
            width: Some(123.25),
            outline: Some(TextOutline {
                width: 1.5,
                color: [0.5, 0.6, 0.7, 0.8],
            }),
            shadow: Some(TextShadow {
                width: 2.5,
                color: [0.9, 1.0, 0.0, 0.25],
            }),
        },
        anchor: ScreenPlace::BottomRight,
        facing: TextFacing::Camera,
        units: TextUnits::Screen,
        light: TextLight::Own(2.5),
        hidden_by_objects: false,
        visible: false,
    }
}

fn scene_with(data: ComponentData) -> SceneDocument {
    let mut scene = SceneDocument::new("Text");
    let entity = EntityData::with_id(Uuid::from_u128(1), "Sign");
    scene.entities = vec![entity.with_component(NAME, data)];
    scene
}

fn scene() -> SceneDocument {
    scene_with(ComponentData::from_value(&text()).expect("the component is written"))
}

/// The texts that a game has after it spawned a scene.
fn spawned(scene: SceneDocument) -> Vec<TextInWorld> {
    let mut app = Game::new().scene_document(scene).into_app();
    app.update();
    let world = app.world_mut();
    let mut texts = world.query::<&TextInWorld>();
    texts.iter(world).cloned().collect()
}

#[test]
fn req_text_006_a_scene_file_gives_the_text_back() {
    let first = scene().to_json().expect("the scene is written");
    let read = SceneDocument::from_json(&first).expect("the scene is read");
    let second = read.to_json().expect("the scene is written");

    assert_eq!(first, second);
    assert_eq!(spawned(read), [text()]);
}

#[test]
fn req_text_006_a_field_that_a_scene_leaves_out_has_its_default() {
    let short = json!({ "text": "Harbour", "look": { "size": 0.5 }, "anchor": "Bottom" });

    let texts = spawned(scene_with(ComponentData::from(short)));

    let expected = TextInWorld::new("Harbour")
        .with_look(TextLook::new(0.5))
        .with_anchor(ScreenPlace::Bottom);
    assert_eq!(texts, [expected]);
}

/// The build step writes the component as bytes, and not as the text it falls back to when
/// the bytes do not give the component back (REQ-SCENE-026). Checked with every field set, and
/// with none.
#[test]
fn req_text_006_a_runtime_scene_has_the_text_as_bytes() {
    let none = SceneSources::new(|_| Err(SceneError::Io(std::io::ErrorKind::NotFound.into())));
    for scene in [scene(), scene_with(ComponentData::from(json!({})))] {
        let built = RuntimeScene::build(&scene, &none, &component_registry());

        let built = built.expect("the scene is built");
        assert!(built.warnings.is_empty(), "{:?}", built.warnings);
        let components = &built.scene.entities[0].components;
        let text = components.iter().find(|(name, _)| name == NAME);
        let (_, data) = text.expect("the entity has the text");
        assert!(matches!(data, EncodedComponent::Binary(_)), "{data:?}");
    }
}

#[test]
fn req_text_006_the_font_of_a_text_is_an_asset_of_its_scene() {
    let level = scene();
    let sources = SceneSources::new(move |_| Ok(level.clone()));
    let reader = Files::good().reader();

    let assets = assets_of_scenes(&["level.vscene"], &sources, &AssetRoot::default(), &reader);

    let assets = assets.expect("the assets are found");
    assert_eq!(assets.names().collect::<Vec<_>>(), [FONT]);
}

/// The font is loaded as other assets are: the entity waits for it, and a font that is
/// missing is marked and does not stop the game.
#[test]
fn req_text_006_a_game_loads_the_font_and_goes_on_without_a_missing_one() {
    let files = Files::good();
    files.write(FONT, FONT_BYTES.to_vec());
    files.write("fonts/broken.ttf", b"not a font".to_vec());
    files.close();
    let mut app = app(&files);
    let mut spawn = |font: &str| {
        let look = TextLook::default().with_font(font);
        let text = TextInWorld::new("Sign").with_look(look);
        app.world_mut().spawn(text)
    };
    let good = spawn(FONT);
    let missing = spawn("fonts/missing.ttf");
    let broken = spawn("fonts/broken.ttf");

    app.update();
    assert!(has::<WaitingForAssets>(&app, good));
    files.open();
    settle(&mut app);

    let fonts = app.world().resource::<Assets<FontFile>>();
    let font = handle::<FontFile>(&app, FONT);
    assert_eq!(fonts.get(&font).map(FontFile::bytes), Some(FONT_BYTES));
    assert!(!has::<WaitingForAssets>(&app, good) && !has::<FailedAssets>(&app, good));
    assert!(has::<FailedAssets>(&app, missing));
    assert!(has::<FailedAssets>(&app, broken));
}
