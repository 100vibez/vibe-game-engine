//! What a menu tells the game, and the input that a game gives to the menus from its own
//! keys, in an app of a `Game` (REQ-UI-009). No window: the reports are sent by hand, as the
//! window loop sends them.

use vibe_engine::core::{MouseButton, WindowReport};
use vibe_engine::ecs::{Entity, EventReader, EventWriter, Res, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;
use vibe_engine::resource;
use vibe_engine::ui::{MenuArea, MenuInputFrom, MenuLayout, MenuTexts, ScreenArea};

/// What the menus told a system of `Update`, frame by frame.
#[derive(Default)]
struct Told {
    moved: Vec<Vec<MenuFocusMoved>>,
    pressed: Vec<Vec<(String, MenuInputFrom)>>,
}
resource!(Told);

fn listen(
    mut moved: EventReader<MenuFocusMoved>,
    mut pressed: EventReader<MenuPressed>,
    mut told: ResMut<Told>,
) {
    let moved = moved.read().copied().collect();
    told.moved.push(moved);
    let pressed = pressed.read().map(|e| (e.button.clone(), e.by)).collect();
    told.pressed.push(pressed);
}

/// The keys of the game for the menus: S for the next button, E to press.
fn s_and_e(keyboard: Res<Keyboard>, mut menus: EventWriter<MenuCommand>) {
    if keyboard.just_pressed(KeyCode::S) {
        menus.send(MenuCommand::Next);
    }
    if keyboard.just_pressed(KeyCode::E) {
        menus.send(MenuCommand::Press);
    }
}

const SIZE: ScreenSize = ScreenSize {
    width: 800,
    height: 600,
};

fn menu() -> Menu {
    Menu::new()
        .label("Paused")
        .button("resume", "Resume")
        .button("restart", "Restart level")
        .button("quit", "Quit")
}

/// A game with the keys S and E in the group `MenuControls`, and the order checked.
fn app() -> App {
    let mut app = Game::new().resource(SIZE).into_app();
    app.check_order(true);
    app.add_system_in(Phase::Input, s_and_e.in_group(MenuControls));
    app.insert_resource(Told::default());
    app.add_system(listen);
    app
}

/// Sends what the window reported, runs a frame, and gives what the menus told in it.
fn frame(
    app: &mut App,
    reports: &[WindowReport],
) -> (Vec<MenuFocusMoved>, Vec<(String, MenuInputFrom)>) {
    for report in reports {
        app.world_mut().send_event(*report);
    }
    app.update();
    let told = app.world().resource::<Told>();
    let moved = told.moved.last().cloned().unwrap_or_default();
    let pressed = told.pressed.last().cloned().unwrap_or_default();
    (moved, pressed)
}

fn key(key: KeyCode, pressed: bool) -> [WindowReport; 1] {
    [WindowReport::Key { key, pressed }]
}

/// The pointer at the middle of an item of the menu.
fn pointer_over(menu: &Menu, item: usize, nudge: f32) -> [WindowReport; 1] {
    let window = ScreenArea {
        size: [SIZE.width, SIZE.height],
        scale: 1.0,
    };
    let area = MenuArea::of(menu.units, window, None);
    let rect = area.to_window(MenuLayout::of(menu, area.screen, &mut MenuTexts::new()).items[item]);
    let x = rect.x + rect.width / 2.0 + nudge;
    let y = rect.y + rect.height / 2.0;
    [WindowReport::PointerMoved { x, y }]
}

fn moved(menu: Entity, from: usize, to: usize, by: MenuInputFrom) -> Vec<MenuFocusMoved> {
    vec![MenuFocusMoved { menu, from, to, by }]
}

#[test]
fn req_ui_009_a_system_of_the_game_in_menu_controls_is_ordered() {
    let mut app = app();

    let unordered = app.unordered_systems();

    assert!(unordered.is_empty(), "{unordered:?}");
}

#[test]
fn req_ui_009_each_move_of_the_focus_is_told_once_in_its_frame() {
    let mut app = app();
    let entity = app.world_mut().spawn(menu());
    let (none, _) = frame(&mut app, &[]);
    assert!(none.is_empty(), "the first button gets the focus: no move");

    // The key of the game moves the focus in the frame in which it goes down.
    let by_game = frame(&mut app, &key(KeyCode::S, true)).0;
    assert_eq!(by_game, moved(entity, 1, 2, MenuInputFrom::Game));
    assert!(frame(&mut app, &key(KeyCode::S, false)).0.is_empty());

    // An arrow, held for frames: one move.
    let by_keys = frame(&mut app, &key(KeyCode::ArrowDown, true)).0;
    assert_eq!(by_keys, moved(entity, 2, 3, MenuInputFrom::Keyboard));
    for _ in 0..3 {
        assert!(frame(&mut app, &[]).0.is_empty(), "held: no move");
    }
    assert!(frame(&mut app, &key(KeyCode::ArrowDown, false))
        .0
        .is_empty());

    // The cursor comes in over the label, and moves within it: no move. Over another button
    // it moves the focus; within that button, and back over the label, it does not.
    let menu = menu();
    assert!(frame(&mut app, &pointer_over(&menu, 0, 0.0)).0.is_empty());
    assert!(frame(&mut app, &pointer_over(&menu, 0, 5.0)).0.is_empty());
    let by_mouse = frame(&mut app, &pointer_over(&menu, 1, 0.0)).0;
    assert_eq!(by_mouse, moved(entity, 3, 1, MenuInputFrom::Mouse));
    assert!(frame(&mut app, &pointer_over(&menu, 1, 5.0)).0.is_empty());
    assert!(frame(&mut app, &pointer_over(&menu, 0, 0.0)).0.is_empty());
}

#[test]
fn req_ui_009_a_pressed_button_tells_what_pressed_it() {
    let mut app = app();
    let menu = menu();
    app.world_mut().spawn(menu.clone());
    frame(&mut app, &[]);

    let (_, by_game) = frame(&mut app, &key(KeyCode::E, true));
    assert_eq!(by_game, [("resume".to_string(), MenuInputFrom::Game)]);
    frame(&mut app, &key(KeyCode::E, false));
    let (_, by_keys) = frame(&mut app, &key(KeyCode::Enter, true));
    assert_eq!(by_keys, [("resume".to_string(), MenuInputFrom::Keyboard)]);
    frame(&mut app, &key(KeyCode::Enter, false));

    frame(&mut app, &pointer_over(&menu, 3, 0.0));
    let left = |pressed| WindowReport::MouseButton {
        button: MouseButton::Left,
        pressed,
    };
    frame(&mut app, &[left(true)]);
    let (_, by_mouse) = frame(&mut app, &[left(false)]);
    assert_eq!(by_mouse, [("quit".to_string(), MenuInputFrom::Mouse)]);
}
