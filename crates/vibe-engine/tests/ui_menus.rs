//! Menus in an app: the keys and the mouse that the window reports reach the menu in front,
//! which sends the pressed button, takes the input from the game and frees the held cursor
//! (REQ-UI-003, REQ-UI-004, REQ-UI-008). No window: the reports are sent by hand, as the window loop sends them.

use vibe_engine::core::{MouseButton, WindowReport};
use vibe_engine::ecs::{Entity, EventReader, Res, ResMut};
use vibe_engine::input::InputPlugin;
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;
use vibe_engine::renderer::{ScreenPlace, TextLook};
use vibe_engine::resource;
use vibe_engine::ui::{
    MenuArea, MenuLayout, MenuLook, MenuTexts, MenuWantsCursor, Rect, ScreenArea, UiPlugin,
};

/// The buttons that were pressed, and what a system of the game saw of the input.
#[derive(Default)]
struct Seen {
    pressed: Vec<(Entity, String)>,
    game: Vec<GameSaw>,
}
resource!(Seen);

#[derive(Clone, Copy, Debug, PartialEq)]
struct GameSaw {
    enter: bool,
    w: bool,
    left: bool,
    raw_delta: (f32, f32),
    position: (f32, f32),
    grabbed: bool,
}

fn see(
    mut pressed: EventReader<MenuPressed>,
    keyboard: Res<Keyboard>,
    mouse: Res<Mouse>,
    cursor: Res<CursorGrab>,
    mut seen: ResMut<Seen>,
) {
    for event in pressed.read() {
        seen.pressed.push((event.menu, event.button.clone()));
    }
    seen.game.push(GameSaw {
        enter: keyboard.just_pressed(KeyCode::Enter),
        w: keyboard.pressed(KeyCode::W),
        left: mouse.just_pressed(MouseButton::Left),
        raw_delta: mouse.raw_delta(),
        position: mouse.position(),
        grabbed: cursor.is_grabbed(),
    });
}

const SIZE: ScreenSize = ScreenSize {
    width: 800,
    height: 600,
};

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.add_plugin(UiPlugin);
    app.insert_resource(Seen::default());
    app.insert_resource(SIZE);
    app.add_system(see);
    app
}

fn pause_menu() -> Menu {
    Menu::new()
        .label("Paused")
        .button("resume", "Resume")
        .button("restart", "Restart level")
        .button("main_menu", "Main menu")
        .button("quit", "Quit")
        .with_back("resume")
}

/// Sends what the window reported and runs a frame.
fn frame(app: &mut App, reports: &[WindowReport]) {
    for report in reports {
        app.world_mut().send_event(*report);
    }
    app.update();
}

fn tap(key: KeyCode) -> [WindowReport; 2] {
    [
        WindowReport::Key { key, pressed: true },
        WindowReport::Key {
            key,
            pressed: false,
        },
    ]
}

fn pressed(app: &App) -> Vec<(Entity, String)> {
    app.world().resource::<Seen>().pressed.clone()
}

fn last_seen(app: &App) -> GameSaw {
    *app.world()
        .resource::<Seen>()
        .game
        .last()
        .expect("a frame ran")
}

#[test]
fn req_ui_003_a_menu_sends_the_button_that_the_keys_press() {
    let mut app = app();
    let menu = app.world_mut().spawn(pause_menu());
    frame(&mut app, &[]);
    let state = *app
        .world()
        .get::<MenuState>(menu)
        .expect("the engine adds the state");
    assert_eq!(state.focused(), Some(1));

    frame(&mut app, &tap(KeyCode::ArrowDown));
    frame(&mut app, &tap(KeyCode::Enter));
    frame(&mut app, &[]);
    assert_eq!(pressed(&app), [(menu, "restart".to_string())], "once");

    frame(&mut app, &tap(KeyCode::Escape));
    assert_eq!(pressed(&app)[1], (menu, "resume".to_string()));
}

/// The cursor at the middle of a button of the menu, as drawn on a screen of [`SIZE`].
fn middle_of(menu: &Menu, item: usize) -> WindowReport {
    let area = ScreenArea {
        size: [SIZE.width, SIZE.height],
        scale: 1.0,
    };
    let rect = MenuLayout::of(menu, area, &mut MenuTexts::new()).items[item];
    WindowReport::PointerMoved {
        x: rect.x + rect.width / 2.0,
        y: rect.y + rect.height / 2.0,
    }
}

fn left(pressed: bool) -> WindowReport {
    WindowReport::MouseButton {
        button: MouseButton::Left,
        pressed,
    }
}

#[test]
fn req_ui_003_the_mouse_clicks_a_button_where_it_was_drawn() {
    let mut app = app();
    let menu = app.world_mut().spawn(pause_menu());
    frame(&mut app, &[middle_of(&pause_menu(), 4)]);
    frame(&mut app, &[middle_of(&pause_menu(), 3), left(true)]);
    let state = *app.world().get::<MenuState>(menu).expect("a state");
    assert_eq!((state.focused(), state.pressed()), (Some(3), Some(3)));
    frame(&mut app, &[left(false)]);
    assert_eq!(pressed(&app), [(menu, "main_menu".to_string())]);

    // Without the size of the screen the cursor cannot be found; the keys still work.
    app.world_mut().remove_resource::<ScreenSize>();
    frame(&mut app, &[middle_of(&pause_menu(), 4), left(true)]);
    frame(&mut app, &[left(false)]);
    assert_eq!(pressed(&app).len(), 1);
}

/// REQ-UI-002, criterion 1: the cursor finds a button where a long label made it wider, as it
/// is drawn.
#[test]
fn req_ui_002_the_mouse_clicks_a_button_that_a_long_text_made_wider() {
    let mut app = app();
    let menu = Menu::new()
        .label("Esc or scroll down: pause")
        .button("ok", "OK")
        .at(ScreenPlace::TopLeft, [0.0, 0.0]);
    let entity = app.world_mut().spawn(menu.clone());
    let area = ScreenArea {
        size: [SIZE.width, SIZE.height],
        scale: 1.0,
    };
    let button = MenuLayout::of(&menu, area, &mut MenuTexts::new()).items[1];
    assert!(button.width > 400.0, "wider than the 280 of the look");
    // Near the right end of the button, where a button of the look would not be.
    let (x, y) = (
        button.x + button.width - 4.0,
        button.y + button.height / 2.0,
    );
    frame(&mut app, &[WindowReport::PointerMoved { x, y }, left(true)]);
    frame(&mut app, &[left(false)]);
    assert_eq!(pressed(&app), [(entity, "ok".to_string())]);
}

/// The pause menu near the top left corner of a fixed view of 160 × 90, in its pixels, which a
/// window of [`SIZE`] shows 5 times as large, from (0, 75), and where its buttons are shown in
/// the window.
fn in_view_pixels() -> (Menu, Vec<Rect>) {
    let mut look = MenuLook::default();
    // Texts that fit a button of 60 pixels: a wider one would widen the rows (REQ-UI-002).
    look.text = TextLook::new(6.0);
    look.button = [60.0, 10.0];
    look.label_size = 8.0;
    look.gap = 2.0;
    look.padding = 2.0;
    let menu = pause_menu()
        .with_look(look)
        .with_units(MenuUnits::ViewPixels)
        .with_modal(false)
        .at(ScreenPlace::TopLeft, [4.0, 4.0]);
    let window = ScreenArea {
        size: [SIZE.width, SIZE.height],
        scale: 1.0,
    };
    let area = MenuArea::of(MenuUnits::ViewPixels, window, Some(FixedView::new(160, 90)));
    let items = MenuLayout::of(&menu, area.screen, &mut MenuTexts::new()).items;
    (
        menu,
        items.into_iter().map(|item| area.to_window(item)).collect(),
    )
}

#[test]
fn req_ui_008_the_mouse_clicks_a_button_in_view_pixels_where_it_was_drawn() {
    let mut app = app();
    let config = RenderConfig {
        smoothing: Smoothing::FixedView(FixedView::new(160, 90)),
        ..RenderConfig::for_2d()
    };
    app.insert_resource(RenderConfigResource(config));
    let (menu, shown) = in_view_pixels();
    // Button 2, 60 × 10 pixels of the view, is 300 × 50 pixels of the window.
    assert_eq!((shown[2].width, shown[2].height), (300.0, 50.0));
    let at = |rect: Rect| WindowReport::PointerMoved {
        x: rect.x + rect.width / 2.0,
        y: rect.y + rect.height / 2.0,
    };
    let entity = app.world_mut().spawn(menu);
    frame(&mut app, &[at(shown[2]), left(true)]);
    assert!(
        !last_seen(&app).left,
        "the menu takes the click over its panel"
    );
    let state = *app.world().get::<MenuState>(entity).expect("a state");
    assert_eq!((state.focused(), state.pressed()), (Some(2), Some(2)));
    frame(&mut app, &[left(false)]);
    assert_eq!(pressed(&app), [(entity, "restart".to_string())]);

    // Beside the panel the game gets the click.
    frame(
        &mut app,
        &[WindowReport::PointerMoved { x: 5.0, y: 80.0 }, left(true)],
    );
    assert!(last_seen(&app).left);
}

#[test]
fn req_ui_003_only_the_menu_in_front_reacts() {
    let mut app = app();
    let back = app.world_mut().spawn(pause_menu().with_order(1));
    let front = app.world_mut().spawn(pause_menu().with_order(2));
    let hidden = app
        .world_mut()
        .spawn(pause_menu().with_order(3).with_visible(false));
    let prompt = app.world_mut().spawn(Menu::new().label("E").with_order(4));
    frame(&mut app, &tap(KeyCode::Enter));
    assert_eq!(pressed(&app), [(front, "resume".to_string())]);
    let active = |app: &App, menu| {
        let state = app.world().get::<MenuState>(menu).copied();
        state.unwrap_or_default().is_active()
    };
    assert!(active(&app, front));
    assert!(!active(&app, back) && !active(&app, hidden) && !active(&app, prompt));

    // The front menu is hidden: the one behind it takes the input, from its first button.
    app.world_mut()
        .get_mut::<Menu>(front)
        .expect("a menu")
        .visible = false;
    frame(&mut app, &tap(KeyCode::ArrowDown));
    frame(&mut app, &tap(KeyCode::Space));
    assert_eq!(pressed(&app)[1], (back, "restart".to_string()));
}

#[test]
fn req_ui_004_a_modal_menu_takes_all_input_from_the_game() {
    let mut app = app();
    let menu = app.world_mut().spawn(pause_menu());
    let w_down = WindowReport::Key {
        key: KeyCode::W,
        pressed: true,
    };
    let motion = WindowReport::RawMotion { x: 5.0, y: -3.0 };
    let place = WindowReport::PointerMoved { x: 10.0, y: 20.0 };
    frame(&mut app, &[w_down, motion, place, left(true)]);
    frame(
        &mut app,
        &[WindowReport::Key {
            key: KeyCode::Enter,
            pressed: true,
        }],
    );
    let saw = last_seen(&app);
    assert!(!saw.enter && !saw.w && !saw.left, "{saw:?}");
    assert_eq!(saw.raw_delta, (0.0, 0.0));
    assert_eq!(
        saw.position,
        (10.0, 20.0),
        "the place of the cursor is kept"
    );

    // Once no menu takes the input, the game has it again.
    app.world_mut()
        .get_mut::<Menu>(menu)
        .expect("a menu")
        .visible = false;
    frame(&mut app, &[motion]);
    let saw = last_seen(&app);
    assert!(saw.w, "the key is still down");
    assert_eq!(saw.raw_delta, (5.0, -3.0));
}

#[test]
fn req_ui_004_a_menu_that_is_not_modal_takes_only_what_it_uses() {
    let mut app = app();
    let menu = pause_menu().with_modal(false);
    app.world_mut().spawn(menu.clone());
    let w_down = WindowReport::Key {
        key: KeyCode::W,
        pressed: true,
    };
    let enter = WindowReport::Key {
        key: KeyCode::Enter,
        pressed: true,
    };
    frame(&mut app, &[w_down, enter]);
    let saw = last_seen(&app);
    assert!(saw.w && !saw.enter, "{saw:?}");

    // The left button is taken over the panel, and not beside it.
    frame(&mut app, &[middle_of(&menu, 0), left(true)]);
    assert!(!last_seen(&app).left);
    let beside = WindowReport::PointerMoved { x: 5.0, y: 5.0 };
    frame(&mut app, &[left(false)]);
    frame(&mut app, &[beside, left(true)]);
    assert!(last_seen(&app).left);
}

#[test]
fn req_ui_004_a_menu_wants_the_cursor_while_it_takes_input() {
    let mut app = app();
    let wants = |app: &App| app.world().resource::<MenuWantsCursor>().0;
    let prompt = app.world_mut().spawn(Menu::new().label("E: pick up"));
    frame(
        &mut app,
        &[WindowReport::Key {
            key: KeyCode::W,
            pressed: true,
        }],
    );
    assert!(!wants(&app), "a prompt has no button");
    assert!(last_seen(&app).w, "and takes nothing");

    let menu = app.world_mut().spawn(pause_menu());
    frame(&mut app, &[]);
    assert!(wants(&app));
    app.world_mut().despawn(menu);
    app.world_mut().despawn(prompt);
    frame(&mut app, &[]);
    assert!(!wants(&app));
}

#[test]
fn req_ui_004_the_held_cursor_is_free_while_a_menu_takes_input() {
    let mut app = app();
    app.world_mut().resource_mut::<CursorGrab>().grab();
    frame(&mut app, &[]);
    assert!(last_seen(&app).grabbed);

    // The game sees the cursor free in the first frame of the menu, and held again in the
    // first frame without it.
    let menu = app.world_mut().spawn(pause_menu());
    frame(&mut app, &[]);
    assert!(!last_seen(&app).grabbed);
    app.world_mut().despawn(menu);
    frame(&mut app, &[]);
    assert!(last_seen(&app).grabbed, "the hold of the game comes back");

    // The focus lost under the menu gives the cursor back for good (REQ-INPUT-011).
    let menu = app.world_mut().spawn(pause_menu());
    frame(&mut app, &[WindowReport::Focused(false)]);
    frame(&mut app, &[WindowReport::Focused(true)]);
    app.world_mut().despawn(menu);
    frame(&mut app, &[]);
    assert!(!last_seen(&app).grabbed, "until the game asks again");
}
