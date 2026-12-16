//! Menus in the pixels of a fixed view (REQ-UI-008).
//!
//! The picture at the size of the view, with its menus, is the reference: in a larger window
//! each of its pixels has to be a square of whole pixels with the same bytes, menus included.

use image::RgbaImage;
use vibe_engine::renderer::{ScreenPlace, TextLook, TextOnScreen};
use vibe_engine::ui::{BoxLook, Menu, MenuLook, MenuState, MenuUnits};

use crate::common::*;
use crate::fixed_view::{fixed, squares, Game2d, BACKGROUND, BORDER, VIEW};
use crate::without_surface::assert_same_bytes;

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const WHITE: [f32; 4] = [1.0; 4];

/// A menu in the middle of the view, in its pixels: a red panel with a green border
/// of one pixel, a label, and two buttons, the second with the focus, whose letters have an
/// outline and a shadow of one pixel.
fn menu() -> Menu {
    let mut look = MenuLook::default();
    look.text = TextLook::new(10.0)
        .with_color(WHITE)
        .with_outline(1.0, [0.0, 0.0, 0.0, 1.0])
        .with_shadow(1.0, BLUE);
    look.label_size = 9.0;
    look.button = [44.0, 13.0];
    look.gap = 2.0;
    look.padding = 3.0;
    look.panel = BoxLook::new(RED).with_border(1.0, GREEN);
    look.normal = BoxLook::new([0.0, 0.0, 0.0, 1.0]).with_border(1.0, GREEN);
    look.focused = BoxLook::new(BLUE).with_border(1.0, WHITE).with_corner(3.0);
    Menu::new()
        .with_look(look)
        .label("Paused")
        .button("go", "Go on")
        .button("quit", "Quit")
        .at(ScreenPlace::Center, [0.0, -3.0])
        .with_units(MenuUnits::ViewPixels)
}

fn count(picture: &RgbaImage, color: [u8; 3]) -> usize {
    picture.pixels().filter(|p| p.0[..3] == color).count()
}

// REQ-UI-008, criteria 2, 3 and 7
#[test]
fn req_ui_008_a_menu_in_view_pixels_is_on_whole_pixels_of_the_view() {
    let mut game = require_gpu!(Game2d::new(&fixed(BORDER)));
    game.fill();
    // A text on the screen, in the middle of the window, under the panel: the menu is in front
    // of it.
    let look = TextLook::new(6.0).with_color([0.0, 1.0, 1.0, 1.0]);
    let text = TextOnScreen::new("x")
        .with_look(look)
        .at(ScreenPlace::Center, [0.0; 2]);
    let world = game.renderer.world_mut();
    world.spawn(text);
    let entity = world.spawn(menu());
    let mut state = MenuState::default();
    state.focus(2);
    world.insert(entity, state);

    let view = game.shoot_as("req_ui_008", VIEW);
    assert!(count(&view, [255, 0, 0]) > 600, "the panel is seen");
    assert!(
        count(&view, [0, 255, 0]) > 150,
        "its border and those of a button"
    );
    assert!(count(&view, [255; 3]) > 40, "letters");
    assert_eq!(
        count(&view, [0, 255, 255]),
        0,
        "the text is behind the panel"
    );
    // The panel is 50 pixels wide in the middle of the view, from 55, with its border.
    let middle = VIEW.1 / 2;
    assert_ne!(view.get_pixel(54, middle).0[..3], [0, 255, 0]);
    assert_eq!(view.get_pixel(55, middle).0[..3], [0, 255, 0]);
    assert_eq!(view.get_pixel(56, middle).0[..3], [255, 0, 0]);
    // In windows of 2 and 3 times the view, the second with a border around it.
    let windows = [((320, 180), 2, [0, 0]), ((640, 359), 3, [80, 44])];
    for (window, factor, corner) in windows {
        let expected = squares(&view, window, factor, corner);
        assert_same_bytes(
            &game.shoot_as("req_ui_008", window),
            &expected,
            &format!("{window:?}"),
        );
    }
}

// REQ-UI-008, criterion 4
#[test]
fn req_ui_008_a_smaller_window_makes_the_menu_smaller_with_the_view() {
    let mut game = require_gpu!(Game2d::new(&fixed(BORDER)));
    let mut panel = Menu::new().with_look(menu().look).label(" ");
    panel.look.panel = BoxLook::new(RED);
    panel.look.button = [100.0, 40.0];
    panel = panel.with_units(MenuUnits::ViewPixels);
    game.renderer.world_mut().spawn(panel);
    // The view is 100 × 56.25 pixels from (0, 16). The panel is 106 × 18 pixels of the view
    // from (27, 36), 66.25 × 11.25 pixels of the window from (16.875, 38.5).
    let shown = game.shoot_as("req_ui_008_smaller", (100, 90));
    let near = |x: u32, y: u32, color: [u8; 3]| {
        let pixel = shown.get_pixel(x, y).0;
        pixel.iter().zip(color).all(|(a, b)| a.abs_diff(b) <= 1)
    };
    assert!(near(50, 44, [255, 0, 0]), "the middle of the panel");
    assert!(near(18, 44, [255, 0, 0]) && !near(15, 44, [255, 0, 0]));
    assert!(near(2, 18, BACKGROUND), "the view beside the panel");
    for x in 0..100 {
        assert!(near(x, 2, BORDER), "nothing on the border: {x}");
    }
}

// REQ-UI-008, criterion 7
#[test]
fn req_ui_008_menus_in_view_pixels_are_behind_menus_in_window_units() {
    let mut game = require_gpu!(Game2d::new(&fixed(BORDER)));
    let panel = |color, units| {
        let mut menu = Menu::new().with_look(menu().look).label(" ");
        menu.look.panel = BoxLook::new(color);
        menu.look.button = [30.0, 10.0];
        menu.with_units(units)
    };
    let world = game.renderer.world_mut();
    world.spawn(panel(RED, MenuUnits::ViewPixels).with_order(5));
    world.spawn(panel(GREEN, MenuUnits::Window).with_order(1));
    let shown = game.shoot_as("req_ui_008_order", (320, 180));
    // The red panel is 36 × 18 pixels of the view, 72 × 36 of the window; the green one,
    // 36 × 18 pixels of the window, is in its middle and in front of it.
    assert_eq!(shown.get_pixel(160, 90).0[..3], [0, 255, 0]);
    assert_eq!(shown.get_pixel(130, 90).0[..3], [255, 0, 0]);
}
