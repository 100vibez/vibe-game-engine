//! The title screen and the pause menu, with the keys and with the mouse.

use platformer::menus::{PauseMenu, TitleScreen};
use platformer::mode::{Mode, Round};
use platformer::player::{self, Player};
use platformer::sound::{Effect, Music, PAUSED_VOLUME};
use vibe_engine::core::{MouseButton, WindowReport};
use vibe_engine::prelude::*;
use vibe_engine::ui::{MenuArea, MenuLayout, MenuTexts, ScreenArea};
use vibe_physics_2d as physics;

use crate::common::{
    camera, effects, hold, loaded, mode, music, on_title, player, put_player, report, seen, tap,
    SCREEN,
};

/// The menu with a component, and its state.
fn menu_of<C: Component>(app: &mut App) -> (Menu, MenuState) {
    let world = app.world_mut();
    let mut menus = world.query_filtered::<(&Menu, Option<&MenuState>), With<C>>();
    let (menu, state) = menus.iter(world).next().expect("the menu is in the world");
    (menu.clone(), state.copied().unwrap_or_default())
}

/// The name of the button with the focus.
fn focused<C: Component>(app: &mut App) -> String {
    let (menu, state) = menu_of::<C>(app);
    let item = state.focused().expect("a button has the focus");
    menu.items[item].button_name().expect("a button").to_owned()
}

/// Clicks a button where the engine shows it in a window of [`SCREEN`], in the pixels of the
/// view.
fn click<C: Component>(app: &mut App, button: &str) {
    let (menu, _) = menu_of::<C>(app);
    let window = ScreenArea {
        size: [SCREEN.width, SCREEN.height],
        scale: 1.0,
    };
    let view = FixedView::new(platformer::VIEW.0, platformer::VIEW.1);
    let area = MenuArea::of(menu.units, window, Some(view));
    let index = menu.button_index(button).expect("the button");
    let mut texts = app.world_mut().resource_mut::<MenuTexts>();
    let rect = area.to_window(MenuLayout::of(&menu, area.screen, &mut texts).items[index]);
    let (x, y) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let left = |pressed| WindowReport::MouseButton {
        button: MouseButton::Left,
        pressed,
    };
    report(app, &[WindowReport::PointerMoved { x, y }]);
    report(app, &[left(true)]);
    report(app, &[left(false)]);
    app.update();
}

#[test]
fn the_game_starts_on_the_title_and_the_keys_start_the_level() {
    let mut app = on_title();
    assert_eq!(mode(&app), Mode::Title);
    assert!(player(&mut app).is_none(), "no character on the title");
    assert!(menu_of::<TitleScreen>(&mut app).0.visible);
    assert!(!menu_of::<PauseMenu>(&mut app).0.visible);
    let title_music = music(&mut app);
    assert_eq!(title_music, [(Music::Title, 1.0, AudioGroup::Music)]);
    assert_eq!(focused::<TitleScreen>(&mut app), "start");
    assert!(effects(&mut app).is_empty(), "no sound for the first focus");

    tap(&mut app, KeyCode::ArrowDown);
    assert_eq!(focused::<TitleScreen>(&mut app), "quit");
    tap(&mut app, KeyCode::W);
    assert_eq!(focused::<TitleScreen>(&mut app), "start");
    tap(&mut app, KeyCode::S);
    tap(&mut app, KeyCode::S);
    assert_eq!(
        focused::<TitleScreen>(&mut app),
        "start",
        "past the end to the start"
    );
    assert_eq!(effects(&mut app), [Effect::MenuMove; 4]);
    hold(&mut app, &[], 5);
    let heard = effects(&mut app);
    assert_eq!(
        heard,
        [Effect::MenuMove; 4],
        "one sound for each move, none after"
    );

    tap(&mut app, KeyCode::Enter);
    app.update();
    assert_eq!(mode(&app), Mode::Playing);
    assert_eq!(effects(&mut app)[4..], [Effect::MenuSelect]);
    assert!(!menu_of::<TitleScreen>(&mut app).0.visible);
    assert_eq!(music(&mut app), [(Music::Level, 1.0, AudioGroup::Music)]);
    assert!(player(&mut app).is_some(), "the character comes in");
}

#[test]
fn the_mouse_starts_the_level_and_quits() {
    let mut app = on_title();
    click::<TitleScreen>(&mut app, "start");
    assert_eq!(mode(&app), Mode::Playing);
    assert!(!app.end_asked(), "Start does not end the game");

    let mut app = on_title();
    click::<TitleScreen>(&mut app, "quit");
    assert_eq!(mode(&app), Mode::Title);
    assert!(app.end_asked(), "Quit asks the engine to end the game");
    assert_eq!(effects(&mut app), [Effect::MenuMove, Effect::MenuSelect]);
}

#[test]
fn req_core_024_quit_by_the_keys_asks_to_end() {
    let mut app = on_title();
    tap(&mut app, KeyCode::ArrowDown);
    assert_eq!(focused::<TitleScreen>(&mut app), "quit");
    assert!(!app.end_asked(), "the focus on Quit does not end the game");
    tap(&mut app, KeyCode::Enter);
    app.update();
    assert!(app.end_asked(), "Quit asks the engine to end the game");
}

#[test]
fn escape_pauses_and_the_game_stands_still() {
    let mut app = loaded();
    hold(&mut app, &[], 40);
    hold(&mut app, &["ArrowRight", "Space"], 10);
    let before = (seen(&mut app), camera(&mut app));
    assert!(!before.0.stands);

    tap(&mut app, KeyCode::Escape);
    assert_eq!(mode(&app), Mode::Paused);
    assert!(menu_of::<PauseMenu>(&mut app).0.visible);
    assert_eq!(effects(&mut app).last(), Some(&Effect::Pause));
    let played = app.world().resource::<Round>().played;
    // D runs, and W jumps: the menu is modal and takes them.
    hold(&mut app, &["D", "W"], 60);
    let after = (seen(&mut app), camera(&mut app));
    assert_eq!(
        after.0.place, before.0.place,
        "the character stands in the air"
    );
    assert_eq!(after.1, before.1, "the camera stands");
    assert_eq!(
        after.0.sprite.rect, before.0.sprite.rect,
        "the sprite stands"
    );
    assert!(app.world().resource::<physics::PhysicsConfig>().paused);
    assert_eq!(
        app.world().resource::<Round>().played,
        played,
        "the time stands"
    );
    assert_eq!(
        music(&mut app),
        [(Music::Level, PAUSED_VOLUME, AudioGroup::Music)]
    );

    // Escape presses Resume: the jump goes on, and the character comes down.
    tap(&mut app, KeyCode::Escape);
    assert_eq!(mode(&app), Mode::Playing);
    hold(&mut app, &[], 60);
    let landed = seen(&mut app);
    assert!(
        landed.stands && landed.place != before.0.place,
        "{landed:?}"
    );
    assert_eq!(music(&mut app)[0].1, 1.0);
}

#[test]
fn restart_puts_the_character_back_at_the_start() {
    let mut app = loaded();
    put_player(&mut app, Vec2::new(30.5, 4.5));
    hold(&mut app, &["ArrowRight"], 20);
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::ArrowDown);
    assert_eq!(focused::<PauseMenu>(&mut app), "restart");
    tap(&mut app, KeyCode::Space);
    app.update();
    assert_eq!(mode(&app), Mode::Playing);
    assert_eq!(seen(&mut app).place, player::START);
    assert_eq!(app.world().resource::<Round>().played, 0.0);
}

#[test]
fn quit_to_title_by_the_mouse() {
    let mut app = loaded();
    hold(&mut app, &[], 10);
    tap(&mut app, KeyCode::Escape);
    click::<PauseMenu>(&mut app, "title");
    assert_eq!(mode(&app), Mode::Title);
    let world = app.world_mut();
    let players = world
        .query_filtered::<Entity, With<Player>>()
        .iter(world)
        .count();
    assert_eq!(players, 0, "the character is gone");
    assert_eq!(music(&mut app)[0].0, Music::Title);
    assert!(menu_of::<TitleScreen>(&mut app).0.visible);
    assert!(!menu_of::<PauseMenu>(&mut app).0.visible);
}
