//! A menu in a scene file, and its font in the assets of a scene (REQ-UI-001, REQ-UI-006).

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
use vibe_engine::ui::MenuItem;
use vibe_engine::{assets_of_scenes, component_registry};

const NAME: &str = "Menu";
const FONT: &str = "fonts/menu.ttf";
const FONT_BYTES: &[u8] = include_bytes!("../../vibe-editor/assets/fonts/Inter-Regular.ttf");

/// A menu in which no field has its default value.
fn menu() -> Menu {
    let mut look = MenuLook::default();
    look.text = look.text.with_font(FONT).with_color([0.1, 0.2, 0.3, 0.4]);
    look.label_size = 41.5;
    look.button = [123.0, 45.0];
    look.widest_row = 0.55;
    look.gap = 3.0;
    look.padding = 4.5;
    look.panel = BoxLook::new([0.5, 0.5, 0.5, 0.5]).with_border(2.0, [1.0, 0.0, 0.0, 1.0]);
    look.normal = BoxLook::new([0.2, 0.2, 0.2, 1.0]).with_corner(6.0);
    look.focused = BoxLook::new([0.9, 0.6, 0.1, 1.0]).with_text_color([0.0, 0.0, 0.0, 1.0]);
    look.pressed = BoxLook::new([0.6, 0.4, 0.1, 1.0]);
    Menu::new()
        .with_look(look)
        .label("Γειά σου")
        .button("start", "Start")
        .button("quit", "Quit")
        .at(ScreenPlace::BottomLeft, [16.0, -16.0])
        .with_order(7)
        .with_back("quit")
        .with_modal(false)
        .with_visible(false)
}

fn scene_with(data: ComponentData) -> SceneDocument {
    let mut scene = SceneDocument::new("Main menu");
    let entity = EntityData::with_id(Uuid::from_u128(1), "Main menu");
    scene.entities = vec![entity.with_component(NAME, data)];
    scene
}

fn scene() -> SceneDocument {
    scene_with(ComponentData::from_value(&menu()).expect("the component is written"))
}

/// The menus that a game has after it spawned a scene.
fn spawned(scene: SceneDocument) -> Vec<Menu> {
    let mut app = Game::new().scene_document(scene).into_app();
    app.update();
    let world = app.world_mut();
    let mut menus = world.query::<&Menu>();
    menus.iter(world).cloned().collect()
}

#[test]
fn req_ui_001_a_scene_file_gives_the_menu_back() {
    let first = scene().to_json().expect("the scene is written");
    let read = SceneDocument::from_json(&first).expect("the scene is read");
    let second = read.to_json().expect("the scene is written");

    assert_eq!(first, second);
    assert_eq!(spawned(read), [menu()]);
}

#[test]
fn req_ui_001_a_field_that_a_scene_leaves_out_has_its_default() {
    let short = json!({
        "items": [
            { "Label": { "text": "Paused" } },
            { "Button": { "name": "resume", "label": "Resume" } }
        ],
        "back": "resume"
    });

    let menus = spawned(scene_with(ComponentData::from(short)));

    let expected = Menu::new()
        .label("Paused")
        .button("resume", "Resume")
        .with_back("resume");
    assert_eq!(menus, [expected]);
    assert_eq!(
        menus[0].items[1],
        MenuItem::Button {
            name: "resume".to_string(),
            label: "Resume".to_string()
        }
    );
}

/// The build step writes the component as bytes (REQ-SCENE-026), with every field set and
/// with none.
#[test]
fn req_ui_001_a_runtime_scene_has_the_menu_as_bytes() {
    let none = SceneSources::new(|_| Err(SceneError::Io(std::io::ErrorKind::NotFound.into())));
    for scene in [scene(), scene_with(ComponentData::from(json!({})))] {
        let built = RuntimeScene::build(&scene, &none, &component_registry());

        let built = built.expect("the scene is built");
        assert!(built.warnings.is_empty(), "{:?}", built.warnings);
        let components = &built.scene.entities[0].components;
        let menu = components.iter().find(|(name, _)| name == NAME);
        let (_, data) = menu.expect("the entity has the menu");
        assert!(matches!(data, EncodedComponent::Binary(_)), "{data:?}");
    }
}

#[test]
fn req_ui_006_the_font_of_a_menu_is_an_asset_of_its_scene() {
    let level = scene();
    let sources = SceneSources::new(move |_| Ok(level.clone()));
    let reader = Files::good().reader();

    let assets = assets_of_scenes(&["menu.vscene"], &sources, &AssetRoot::default(), &reader);

    let assets = assets.expect("the assets are found");
    assert_eq!(assets.names().collect::<Vec<_>>(), [FONT]);
}

/// The font is loaded as other assets are: the entity waits for it, and a font that is
/// missing is marked and does not stop the game.
#[test]
fn req_ui_006_a_game_loads_the_font_of_a_menu() {
    let files = Files::good();
    files.write(FONT, FONT_BYTES.to_vec());
    files.close();
    let mut app = app(&files);
    let mut spawn = |font: &str| {
        let mut look = MenuLook::default();
        look.text = look.text.with_font(font);
        let menu = Menu::new().with_look(look).button("start", "Start");
        app.world_mut().spawn(menu)
    };
    let good = spawn(FONT);
    let missing = spawn("fonts/missing.ttf");

    app.update();
    assert!(has::<WaitingForAssets>(&app, good));
    files.open();
    settle(&mut app);

    let fonts = app.world().resource::<Assets<FontFile>>();
    let font = handle::<FontFile>(&app, FONT);
    assert_eq!(fonts.get(&font).map(FontFile::bytes), Some(FONT_BYTES));
    assert!(!has::<WaitingForAssets>(&app, good) && !has::<FailedAssets>(&app, good));
    assert!(has::<FailedAssets>(&app, missing));
}
