//! The title screen and the pause menu, with the keys and with the mouse.

use sprite_game::field;
use sprite_game::hero::START;
use sprite_game::menus::{PauseMenu, TitleScreen};
use sprite_game::mode::{Mode, Round};
use sprite_game::sound::{Effect, Music, PAUSED_VOLUME};
use sprite_game::stars::Score;
use vibe_engine::core::{MouseButton, WindowReport};
use vibe_engine::prelude::*;
use vibe_engine::ui::{MenuArea, MenuLayout, MenuTexts, ScreenArea};

use crate::common::{
    camera, effects, hero, hold, loaded, mode, music, on_title, report, stars_left, tap, text,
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
    let view = FixedView::new(sprite_game::VIEW.0, sprite_game::VIEW.1);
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

/// Whether every list of frames stands still.
fn all_paused(app: &mut App) -> bool {
    let world = app.world_mut();
    let mut animations = world.query::<&SpriteAnimation>();
    animations.iter(world).all(|animation| animation.paused)
}

#[test]
fn the_game_starts_on_the_title_and_the_keys_start_it() {
    let app = sprite_game::game().into_app();
    assert_eq!(
        mode(&app),
        Mode::Title,
        "the game starts on the title screen"
    );
    let mut app = on_title();
    assert_eq!(mode(&app), Mode::Title);
    assert!(!hero(&mut app).1.visible, "no character on the title");
    assert_eq!(text(&mut app, "Score"), None);
    assert_eq!(stars_left(&mut app), field::stars().count());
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
    let (place, sprite, _) = hero(&mut app);
    assert!(sprite.visible, "the character comes");
    assert_eq!((place, camera(&mut app)), (START, START));
    assert!(text(&mut app, "Score").is_some());
}

#[test]
fn the_mouse_starts_the_game_and_quits() {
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
    hold(&mut app, &["ArrowRight"], 10);
    let before = (hero(&mut app), camera(&mut app));

    tap(&mut app, KeyCode::Escape);
    assert_eq!(mode(&app), Mode::Paused);
    assert!(menu_of::<PauseMenu>(&mut app).0.visible);
    assert_eq!(effects(&mut app).last(), Some(&Effect::Pause));
    let played = app.world().resource::<Round>().played;
    // D walks, and W would too: the menu is modal and takes them, and the character stands.
    hold(&mut app, &["D", "W"], 60);
    let after = (hero(&mut app), camera(&mut app));
    assert_eq!(after.0 .0, before.0 .0, "the character stands");
    assert_eq!(after.1, before.1, "the camera stands");
    assert_eq!(after.0 .1.rect, before.0 .1.rect, "its frame stands");
    assert!(all_paused(&mut app), "the stars do not twinkle");
    let round = app.world().resource::<Round>().played;
    assert_eq!(round, played, "the time stands");
    assert_eq!(
        music(&mut app),
        [(Music::Level, PAUSED_VOLUME, AudioGroup::Music)]
    );

    // Escape presses Resume, and the character walks on.
    tap(&mut app, KeyCode::Escape);
    assert_eq!(mode(&app), Mode::Playing);
    hold(&mut app, &["ArrowRight"], 10);
    assert!(hero(&mut app).0.x > before.0 .0.x + 0.5);
    assert!(!all_paused(&mut app));
    assert_eq!(music(&mut app)[0].1, 1.0);
}

#[test]
fn restart_puts_the_stars_and_the_character_back() {
    let mut app = loaded();
    let all = field::stars().count();
    // The nearest star is four squares to the left.
    hold(&mut app, &["A"], 60);
    assert_eq!(app.world().resource::<Score>().taken, 1);
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::ArrowDown);
    assert_eq!(focused::<PauseMenu>(&mut app), "restart");
    tap(&mut app, KeyCode::Space);
    app.update();
    assert_eq!(mode(&app), Mode::Playing);
    let (place, _, animation) = hero(&mut app);
    assert_eq!((place, animation.list.as_str()), (START, "stand_down"));
    assert_eq!(*app.world().resource::<Score>(), Score { taken: 0, all });
    assert_eq!(stars_left(&mut app), all);
    assert_eq!(app.world().resource::<Round>().played, 0.0);
}

#[test]
fn quit_to_title_by_the_mouse() {
    let mut app = loaded();
    hold(&mut app, &["A"], 60);
    tap(&mut app, KeyCode::Escape);
    click::<PauseMenu>(&mut app, "title");
    assert_eq!(mode(&app), Mode::Title);
    assert!(!hero(&mut app).1.visible, "the character is gone");
    assert_eq!(stars_left(&mut app), field::stars().count());
    assert_eq!(music(&mut app)[0].0, Music::Title);
    assert!(menu_of::<TitleScreen>(&mut app).0.visible);
    assert!(!menu_of::<PauseMenu>(&mut app).0.visible);
    assert_eq!(text(&mut app, "Score"), None);
}
