//! The layout of a menu and how it reacts, as logic without a window (REQ-UI-002,
//! REQ-UI-003). The tests with the systems of an app are in `tests/ui_menus.rs`, those of the
//! pictures in `tests/render_features/menus.rs`.

use vibe_renderer::{FixedView, ScreenPlace};

use super::react::{react, rest, Keys, Pointer, Reaction};
use super::*;

const SCREEN: ScreenArea = ScreenArea {
    size: [800, 600],
    scale: 1.0,
};

/// A title and three buttons, in a look with round numbers: buttons of 200 x 40, labels of
/// size 20 (26 high), a gap of 10 and a padding of 20.
fn menu() -> Menu {
    let mut look = MenuLook::default();
    look.button = [200.0, 40.0];
    look.label_size = 20.0;
    look.gap = 10.0;
    look.padding = 20.0;
    Menu::new()
        .with_look(look)
        .label("Paused")
        .button("resume", "Resume")
        .button("restart", "Restart level")
        .button("quit", "Quit")
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect {
        x,
        y,
        width,
        height,
    }
}

#[test]
fn req_ui_002_items_are_in_a_column_in_the_panel() {
    let layout = MenuLayout::of(&menu(), SCREEN, &mut MenuTexts::new());
    // 20 + 26 + 10 + 40 + 10 + 40 + 10 + 40 + 20 = 216 high, 240 wide, in the centre.
    assert_eq!(layout.panel, rect(280.0, 192.0, 240.0, 216.0));
    let tops: Vec<f32> = layout.items.iter().map(|item| item.y).collect();
    assert_eq!(tops, [212.0, 248.0, 298.0, 348.0]);
    for item in &layout.items {
        assert_eq!((item.x, item.width), (300.0, 200.0));
    }
    let heights: Vec<f32> = layout.items.iter().map(|item| item.height).collect();
    assert_eq!(heights, [26.0, 40.0, 40.0, 40.0]);

    let two_lines = Menu::new().with_look(menu().look).label("a\nb");
    assert_eq!(
        MenuLayout::of(&two_lines, SCREEN, &mut MenuTexts::new()).items[0].height,
        52.0
    );
}

#[test]
fn req_ui_002_the_panel_is_at_its_place() {
    let at = |place, offset| {
        MenuLayout::of(&menu().at(place, offset), SCREEN, &mut MenuTexts::new()).panel
    };
    assert_eq!(
        at(ScreenPlace::TopLeft, [0.0; 2]),
        rect(0.0, 0.0, 240.0, 216.0)
    );
    assert_eq!(
        at(ScreenPlace::BottomRight, [0.0; 2]),
        rect(560.0, 384.0, 240.0, 216.0)
    );
    assert_eq!(
        at(ScreenPlace::Top, [10.0, 16.0]),
        rect(290.0, 16.0, 240.0, 216.0)
    );
    // A window of another size: the panel stays at its place.
    let wide = ScreenArea {
        size: [1600, 600],
        scale: 1.0,
    };
    let right = MenuLayout::of(
        &menu().at(ScreenPlace::Right, [-8.0, 0.0]),
        wide,
        &mut MenuTexts::new(),
    )
    .panel;
    assert_eq!(right, rect(1352.0, 192.0, 240.0, 216.0));
}

#[test]
fn req_ui_002_lengths_follow_the_display_scale() {
    let one = MenuLayout::of(
        &menu().at(ScreenPlace::TopLeft, [5.0, 5.0]),
        SCREEN,
        &mut MenuTexts::new(),
    );
    let two = ScreenArea {
        size: [1600, 1200],
        scale: 2.0,
    };
    let two = MenuLayout::of(
        &menu().at(ScreenPlace::TopLeft, [5.0, 5.0]),
        two,
        &mut MenuTexts::new(),
    );
    let doubled = |r: Rect| rect(r.x * 2.0, r.y * 2.0, r.width * 2.0, r.height * 2.0);
    assert_eq!(two.panel, doubled(one.panel));
    let items: Vec<Rect> = one.items.into_iter().map(doubled).collect();
    assert_eq!(two.items, items);

    // A scale that cannot be used is taken as 1.
    for scale in [0.0, -1.0, f32::NAN] {
        let area = ScreenArea { scale, ..SCREEN };
        assert_eq!(
            MenuLayout::of(&menu(), area, &mut MenuTexts::new()),
            MenuLayout::of(&menu(), SCREEN, &mut MenuTexts::new())
        );
    }
}

#[test]
fn req_ui_002_edges_are_on_whole_pixels() {
    let mut odd = menu().at(ScreenPlace::Center, [0.3, 0.6]);
    odd.look.label_size = 17.3;
    odd.look.gap = 7.7;
    let area = ScreenArea {
        size: [801, 599],
        scale: 1.25,
    };
    let layout = MenuLayout::of(&odd, area, &mut MenuTexts::new());
    let whole = |r: &Rect| {
        [r.x, r.y, r.width, r.height]
            .iter()
            .all(|v| v.fract() == 0.0)
    };
    assert!(whole(&layout.panel), "{:?}", layout.panel);
    assert!(layout.items.iter().all(whole), "{:?}", layout.items);
}

/// A window of 1440 × 820 with a fixed view of 320 × 180: shown 4 times, from (0, 50).
const WINDOW: ScreenArea = ScreenArea {
    size: [1440, 820],
    scale: 1.5,
};
const VIEW: FixedView = FixedView::new(320, 180);

#[test]
fn req_ui_008_a_menu_in_view_pixels_is_laid_out_in_the_view() {
    let area = MenuArea::of(MenuUnits::ViewPixels, WINDOW, Some(VIEW));
    let view = ScreenArea {
        size: [320, 180],
        scale: 1.0,
    };
    assert_eq!(
        (area.screen, area.corner, area.factor),
        (view, [80.0, 50.0], 4.0)
    );
    let mut odd = menu().with_units(MenuUnits::ViewPixels);
    odd.look.label_size = 17.3;
    let layout = MenuLayout::of(&odd, area.screen, &mut MenuTexts::new());
    // A label of 17.3 × 1.3 pixels of the view is 22 high: every edge is on a pixel of the view.
    assert_eq!(layout.items[0].height, 22.0);
    assert_eq!(layout.panel, rect(40.0, -16.0, 240.0, 212.0));
    let shown = area.to_window(layout.items[1]);
    assert_eq!(
        shown,
        rect(80.0 + 4.0 * 60.0, 50.0 + 4.0 * 36.0, 800.0, 160.0)
    );

    // A menu in the units of the window is laid out in the window, with a fixed view too.
    let window = MenuArea::of(MenuUnits::Window, WINDOW, Some(VIEW));
    assert_eq!(window, MenuArea::window(WINDOW));
    assert_eq!((window.corner, window.factor), ([0.0; 2], 1.0));
}

#[test]
fn req_ui_008_without_a_fixed_view_view_pixels_are_window_units() {
    let area = MenuArea::of(MenuUnits::ViewPixels, WINDOW, None);
    assert_eq!(area, MenuArea::window(WINDOW));
    assert_eq!(Menu::new().units, MenuUnits::Window);
}

#[test]
fn req_ui_008_a_point_of_the_window_is_found_in_the_view() {
    let area = MenuArea::of(MenuUnits::ViewPixels, WINDOW, Some(VIEW));
    assert_eq!(area.from_window([80.0, 50.0]), [0.0, 0.0]);
    assert_eq!(area.from_window([1359.0, 769.0]), [319.75, 179.75]);
    assert_eq!(area.from_window([0.0, 0.0]), [-20.0, -12.5]);
    // A window smaller than the view: the view is made smaller, in its middle.
    let small = ScreenArea {
        size: [160, 100],
        scale: 1.0,
    };
    let area = MenuArea::of(MenuUnits::ViewPixels, small, Some(VIEW));
    assert_eq!((area.corner, area.factor), ([0.0, 5.0], 0.5));
    assert_eq!(area.from_window([80.0, 50.0]), [160.0, 90.0]);
}

#[test]
fn req_ui_003_only_buttons_are_found_under_the_cursor() {
    let menu = menu();
    let layout = MenuLayout::of(&menu, SCREEN, &mut MenuTexts::new());
    assert_eq!(layout.button_at(&menu, [300.0, 248.0]), Some(1), "top left");
    assert_eq!(
        layout.button_at(&menu, [499.0, 287.0]),
        Some(1),
        "bottom right"
    );
    assert_eq!(layout.button_at(&menu, [500.0, 260.0]), None, "right of it");
    assert_eq!(layout.button_at(&menu, [400.0, 292.0]), None, "in the gap");
    assert_eq!(
        layout.button_at(&menu, [400.0, 220.0]),
        None,
        "on the label"
    );
    assert_eq!(
        layout.button_at(&menu, [290.0, 260.0]),
        None,
        "on the panel"
    );
}

/// What a menu that did not take input before does with the keys of each frame.
fn after_keys(menu: &Menu, frames: &[Keys]) -> Vec<Reaction> {
    let mut state = MenuState::default();
    let mut reactions = Vec::new();
    for keys in frames {
        let reaction = react(menu, state, None, *keys, Pointer::default());
        state = reaction.state;
        reactions.push(reaction);
    }
    reactions
}

fn focus_of(reactions: &[Reaction]) -> Vec<Option<usize>> {
    reactions.iter().map(|r| r.state.focused()).collect()
}

const NONE: Keys = Keys::none(MenuInputFrom::Keyboard);
const DOWN: Keys = Keys { down: true, ..NONE };
const UP: Keys = Keys { up: true, ..NONE };
const TAB: Keys = Keys { next: true, ..NONE };
const SHIFT_TAB: Keys = Keys {
    previous: true,
    ..NONE
};
const ENTER: Keys = Keys {
    accept: true,
    ..NONE
};
const ESCAPE: Keys = Keys { back: true, ..NONE };

#[test]
fn req_ui_003_the_keys_move_the_focus_over_the_buttons() {
    let menu = menu();
    let frames = [NONE, DOWN, DOWN, DOWN, UP, UP, TAB, SHIFT_TAB, SHIFT_TAB];
    let focus = focus_of(&after_keys(&menu, &frames));
    // The label, item 0, never has the focus. Past the last button is the first.
    let expected = [1, 2, 3, 1, 3, 2, 3, 2, 1].map(Some);
    assert_eq!(focus, expected);
    assert!(after_keys(&menu, &[NONE])[0].state.is_active());
}

#[test]
fn req_ui_003_enter_presses_the_focused_button_and_escape_the_back_button() {
    let menu = menu();
    let pressed = |frames: &[Keys], menu: &Menu| {
        let reactions = after_keys(menu, frames);
        let names = reactions
            .into_iter()
            .map(|r| r.pressed.map(|(name, _)| name));
        names.collect::<Vec<_>>()
    };
    let named = |name: &str| Some(name.to_string());
    assert_eq!(pressed(&[DOWN, ENTER], &menu), [None, named("restart")]);
    assert_eq!(
        pressed(&[ESCAPE], &menu),
        [None],
        "the menu has no back button"
    );
    let with_back = menu.with_back("resume");
    assert_eq!(
        pressed(&[DOWN, ESCAPE], &with_back),
        [None, named("resume")]
    );
}

#[test]
fn req_ui_003_a_menu_without_buttons_does_not_react() {
    let prompt = Menu::new().label("E: pick up");
    let reaction = react(
        &prompt,
        MenuState::default(),
        None,
        ENTER,
        Pointer::default(),
    );
    assert_eq!(reaction.state, MenuState::default());
    assert_eq!(reaction.pressed, None);
    assert!(!prompt.takes_input());
}

#[test]
fn req_ui_003_the_game_can_give_the_focus_and_a_shown_menu_starts_at_the_first_button() {
    let menu = menu();
    let mut state = MenuState::default();
    state.focus(3);
    let reaction = react(&menu, state, None, NONE, Pointer::default());
    assert_eq!(reaction.state.focused(), Some(3));

    // Not a button: the first button has the focus.
    state.focus(0);
    let reaction = react(&menu, state, None, NONE, Pointer::default());
    assert_eq!(reaction.state.focused(), Some(1));

    // A menu that stops taking the input starts again at the first button.
    let mut active = reaction.state;
    active.focus(2);
    let rested = rest(active);
    assert!(!rested.is_active());
    let again = react(&menu, rested, None, NONE, Pointer::default());
    assert_eq!(again.state.focused(), Some(1));
}

/// The pointer at the middle of an item, having moved there.
fn over(layout: &MenuLayout, item: usize) -> Pointer {
    let rect = layout.items[item];
    Pointer {
        at: Some([rect.x + rect.width / 2.0, rect.y + rect.height / 2.0]),
        moved: true,
        ..Pointer::default()
    }
}

#[test]
fn req_ui_003_the_mouse_focuses_and_clicks_a_button() {
    let menu = menu();
    let layout = MenuLayout::of(&menu, SCREEN, &mut MenuTexts::new());
    let step = |state, pointer| react(&menu, state, Some(&layout), NONE, pointer);

    let hovered = step(MenuState::default(), over(&layout, 3));
    assert_eq!(
        hovered.state.focused(),
        Some(3),
        "moving over it focuses it"
    );
    let down = Pointer {
        went_down: true,
        moved: false,
        ..over(&layout, 2)
    };
    let held = step(hovered.state, down);
    assert_eq!(
        (held.state.focused(), held.state.pressed()),
        (Some(2), Some(2))
    );
    assert_eq!(held.pressed, None, "not before the button goes up");
    let up = Pointer {
        went_up: true,
        moved: false,
        ..over(&layout, 2)
    };
    let clicked = step(held.state, up);
    let by_mouse = Some(("restart".to_string(), MenuInputFrom::Mouse));
    assert_eq!(clicked.pressed, by_mouse);
    assert_eq!(clicked.state.pressed(), None);

    // Down on one button and up on another, or outside: nothing is pressed.
    let other = Pointer {
        went_up: true,
        ..over(&layout, 3)
    };
    assert_eq!(step(held.state, other).pressed, None);
    let outside = Pointer {
        at: Some([10.0, 10.0]),
        went_up: true,
        ..Pointer::default()
    };
    assert_eq!(step(held.state, outside).pressed, None);
    // Down and up on the label.
    let label = Pointer {
        went_down: true,
        went_up: true,
        ..over(&layout, 0)
    };
    assert_eq!(step(hovered.state, label).pressed, None);
}

fn moves_of(reactions: &[Reaction]) -> Vec<Option<(usize, MenuInputFrom)>> {
    reactions.iter().map(|r| r.moved).collect()
}

#[test]
fn req_ui_009_a_move_of_the_focus_by_the_keys_is_told_once() {
    let menu = menu();
    let frames = [NONE, DOWN, NONE, UP, UP, NONE];
    let moves = moves_of(&after_keys(&menu, &frames));
    // The first button gets the focus when the menu comes up: no move. Up from the first
    // goes to the last.
    let by_keys = |from| Some((from, MenuInputFrom::Keyboard));
    assert_eq!(
        moves,
        [None, by_keys(1), None, by_keys(2), by_keys(1), None]
    );

    // The game gives the focus: no move.
    let mut state = MenuState::default();
    state.focus(3);
    assert_eq!(
        react(&menu, state, None, NONE, Pointer::default()).moved,
        None
    );
}

#[test]
fn req_ui_009_commands_of_the_game_move_and_press_as_the_keys() {
    let menu = menu().with_back("resume");
    let game = Keys::none(MenuInputFrom::Game);
    let next = Keys { next: true, ..game };
    let press = Keys {
        accept: true,
        ..game
    };
    let back = Keys { back: true, ..game };
    let reactions = after_keys(&menu, &[NONE.and(next), NONE.and(press), back]);
    assert_eq!(reactions[0].moved, Some((1, MenuInputFrom::Game)));
    let pressed = |name: &str| Some((name.to_string(), MenuInputFrom::Game));
    assert_eq!(reactions[1].pressed, pressed("restart"));
    assert_eq!(reactions[2].pressed, pressed("resume"));

    // A key of the keyboard in the same frame: the keyboard moved it.
    let both = after_keys(&menu, &[DOWN.and(next)]);
    assert_eq!(both[0].moved, Some((1, MenuInputFrom::Keyboard)));
    assert_eq!(
        both[0].state.focused(),
        Some(2),
        "two of one kind count once"
    );
}

#[test]
fn req_ui_009_a_move_of_the_focus_by_the_mouse_is_told_once() {
    let menu = menu();
    let layout = MenuLayout::of(&menu, SCREEN, &mut MenuTexts::new());
    let step = |state, keys, pointer| react(&menu, state, Some(&layout), keys, pointer);

    let hovered = step(MenuState::default(), NONE, over(&layout, 3));
    assert_eq!(hovered.moved, Some((1, MenuInputFrom::Mouse)));
    let again = step(hovered.state, NONE, over(&layout, 3));
    assert_eq!(again.moved, None, "over the button that has the focus");
    let label = step(hovered.state, NONE, over(&layout, 0));
    assert_eq!(label.moved, None, "over the label");
    // The keys move it away and the cursor back in one frame: no move.
    let back = step(hovered.state, UP, over(&layout, 3));
    assert_eq!((back.moved, back.state.focused()), (None, Some(3)));
}
