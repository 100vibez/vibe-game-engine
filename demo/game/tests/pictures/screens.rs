//! REQ-DEMO-019: the title and the End as the game shows them, with their menus.
//!
//! The title is the Courtyard without its player and exits, seen from the first pose of the
//! camera that travels round it, under the menu of the title with Start in focus. The End is
//! its scene with the first page of the credits and Next in focus. The menus are those of the
//! demo (`title_menu`, the menu of `End.vscene` and the pages of `credits`), drawn by the
//! engine over the picture, laid out as in a window of 1280 × 720.

use std::path::Path;

use vibe_demo::credits::{credits, pages, show, shown, NEXT};
use vibe_demo::menus::{title_menu, START, TITLE};
use vibe_demo::title::TITLE_EV100;
use vibe_demo::{TitleTravel, PROJECT_FOLDER};
use vibe_engine::assets::AssetRoot;
use vibe_engine::core::{Name, Transform};
use vibe_engine::ecs::Entity;
use vibe_engine::prelude::{Menu, MenuState};
use vibe_engine::render::{DisplayScale, HeadlessRenderer};
use vibe_engine::renderer::{Camera, CameraExposure};
use vibe_engine::scene::SceneDocument;

use super::{check, kept, picture, render_config, Picture, DRAWN, FRAMES};

/// The names of the pictures of this file.
pub const NAMES: [&str; 2] = ["menu", "end"];

/// The seconds of travel of the title camera in the picture: its first pose.
const TITLE_SECONDS: f32 = 0.0;

fn scene(name: &str) -> SceneDocument {
    let file = Path::new(PROJECT_FOLDER).join("Content/Scenes").join(name);
    SceneDocument::load(file).expect("the scene is read")
}

fn renderer(scene: SceneDocument) -> HeadlessRenderer {
    let (width, height) = DRAWN;
    let mut renderer = HeadlessRenderer::new(scene, render_config(), width, height)
        .unwrap_or_else(|err| panic!("the scene is not drawn: {err}"));
    let world = renderer.world_mut();
    world.insert_resource(AssetRoot::new(PROJECT_FOLDER));
    // The picture is half of 1280 × 720: the menus are laid out as there, and drawn at half
    // the size.
    world.insert_resource(DisplayScale(0.5));
    renderer
}

/// The entities of the world with one of these names.
fn named(renderer: &mut HeadlessRenderer, names: &[String]) -> Vec<Entity> {
    let world = renderer.world_mut();
    let mut query = world.query::<(Entity, &Name)>();
    let found = query
        .iter(world)
        .filter(|(_, name)| names.iter().any(|n| n == name.as_str()));
    found.map(|(entity, _)| entity).collect()
}

/// A menu with the focus on one of its buttons.
fn focused(menu: &Menu, button: &str) -> MenuState {
    let mut state = MenuState::default();
    state.focus(menu.button_index(button).expect("the button"));
    state
}

/// What the picture of the title must show: the name of the game, Start in focus and Quit.
pub fn assert_title(menu: &Menu, state: &MenuState) {
    assert!(menu.visible, "the title menu is shown");
    assert_eq!(menu.items[0].text(), TITLE);
    assert_eq!(
        state.focused(),
        menu.button_index(START),
        "Start is in focus"
    );
    assert_eq!(menu.buttons().count(), 2, "Start and Quit");
}

/// What the picture of the End must show: the thanks, the first page and Next in focus.
pub fn assert_end(menu: &Menu, state: &MenuState) {
    assert!(menu.visible, "the End is shown");
    assert_eq!(menu.items[0].text(), "Thank you for playing");
    assert_eq!(
        shown(menu),
        Some(pages(&credits())[0].as_str()),
        "the first page"
    );
    assert_eq!(state.focused(), menu.button_index(NEXT), "Next is in focus");
}

/// The title: the Courtyard as the title shows it, from the travelling camera, with its menu.
fn draw_menu() -> Picture {
    let courtyard = scene("Courtyard.vscene");
    let gameplay = courtyard.entities.iter().filter(|entity| {
        ["Player", "LevelExit"]
            .iter()
            .any(|kind| entity.get_component(kind).is_some())
    });
    let mut left_out: Vec<String> = gameplay.map(|entity| entity.name.clone()).collect();
    left_out.push("Camera".to_owned());
    let mut renderer = renderer(courtyard);
    for entity in named(&mut renderer, &left_out) {
        renderer.world_mut().set_active(entity, false);
    }
    let (position, rotation) = TitleTravel::default().pose(TITLE_SECONDS);
    let menu = title_menu();
    let state = focused(&menu, START);
    assert_title(&menu, &state);
    let world = renderer.world_mut();
    world.spawn((
        Transform::from_position(position).with_rotation(rotation),
        Camera::perspective(70.0, 0.1, 500.0),
        CameraExposure::new(TITLE_EV100),
    ));
    world.spawn((menu, state));
    picture(&mut renderer, "menu", FRAMES)
}

/// The menu of the End, as its scene has it.
pub fn end_menu(end: &SceneDocument) -> Menu {
    let ending = end
        .find_entity_by_name("Ending")
        .expect("the menu of the End");
    let menu = ending.get_component("Menu").expect("a menu");
    menu.to_value().expect("the menu is read")
}

/// The End with its first page of credits. The renderer spawns the components of the engine
/// that draw; the menu of the scene is put on its entity as the game spawns it.
fn draw_end() -> Picture {
    let end = scene("End.vscene");
    let mut menu = end_menu(&end);
    let mut renderer = renderer(end);
    let ending = named(&mut renderer, &["Ending".to_owned()]);
    let &[ending] = ending.as_slice() else {
        panic!("the End has one menu");
    };
    let world = renderer.world_mut();
    show(&mut menu, &pages(&credits())[0]);
    let state = focused(&menu, NEXT);
    assert_end(&menu, &state);
    world.insert(ending, (menu, state));
    picture(&mut renderer, "end", FRAMES)
}

fn draw(name: &str) -> Picture {
    match name {
        "menu" => draw_menu(),
        "end" => draw_end(),
        _ => panic!("unknown demo view {name:?}"),
    }
}

/// Writes the kept picture of one view of this file, if it is one of them.
pub fn update(name: &std::ffi::OsStr) -> bool {
    let Some(name) = NAMES.into_iter().find(|known| name == *known) else {
        return false;
    };
    std::fs::write(kept(name), draw(name).ppm()).expect("the kept picture is written");
    true
}

/// Compares each view of this file with its kept picture, and gives the names drawn.
pub fn check_views() -> Vec<&'static str> {
    for name in NAMES {
        check(name, &draw(name));
    }
    NAMES.to_vec()
}
