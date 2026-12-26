//! Menus over the picture (REQ-UI-005, REQ-UI-002).
//!
//! Each test draws a picture without a menu first. The colours of the menus are pure red,
//! green and blue, which are the same in linear light and on the screen, so a pixel of a box
//! has exactly the colour of its look.

use image::{Rgba, RgbaImage};

use crate::common::*;
use vibe_engine::assets::{AssetNames, Assets, Handle};
use vibe_engine::core::App;
use vibe_engine::ecs::Entity;
use vibe_engine::input::InputPlugin;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::FontFile;
use vibe_engine::render::{DisplayScale, HeadlessRenderer};
use vibe_engine::renderer::{RenderConfig, ScreenPlace, TextLook, TextOnScreen};
use vibe_engine::ui::{
    BoxLook, Menu, MenuLayout, MenuLook, MenuState, MenuTexts, Rect, ScreenArea, UiPlugin,
};

const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
const WHITE: [f32; 4] = [1.0; 4];

struct Screen {
    renderer: HeadlessRenderer,
    empty: RgbaImage,
}

impl Screen {
    fn new() -> Option<Self> {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 6.0), Vec3::ZERO);
        scene.sun(sun_light());
        let mut renderer = scene.renderer(&RenderConfig::default())?;
        let empty = renderer.render(1).expect("frame should render");
        Some(Self { renderer, empty })
    }

    fn add(&mut self, menu: Menu) -> Entity {
        self.renderer.world_mut().spawn(menu)
    }

    /// The picture, which is also written to a file for review.
    fn picture(&mut self, name: &str) -> RgbaImage {
        let picture = self.renderer.render(1).expect("frame should render");
        let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("../render-tests");
        std::fs::create_dir_all(&folder).expect("create image directory");
        let file = folder.join(format!("menu_{name}.png"));
        picture.save(file).expect("save image");
        picture
    }

    fn clear(&mut self, entities: &[Entity]) {
        for entity in entities {
            assert!(self.renderer.world_mut().despawn(*entity));
        }
    }
}

/// A small menu in pure colours: a red panel, green buttons, and a blue one with the focus.
fn menu() -> Menu {
    let mut look = MenuLook::default();
    look.text = TextLook::new(16.0).with_color(WHITE);
    look.label_size = 16.0;
    look.button = [160.0, 30.0];
    look.gap = 6.0;
    look.padding = 10.0;
    look.panel = BoxLook::new(RED);
    look.normal = BoxLook::new(GREEN);
    look.focused = BoxLook::new(BLUE);
    Menu::new()
        .with_look(look)
        .label("Paused")
        .button("resume", "Resume")
        .button("quit", "Quit")
}

fn layout(menu: &Menu, scale: f32) -> MenuLayout {
    let area = ScreenArea {
        size: [WIDTH, HEIGHT],
        scale,
    };
    MenuLayout::of(menu, area, &mut MenuTexts::new())
}

fn rgba(color: [f32; 4]) -> Rgba<u8> {
    Rgba(color.map(|channel| (channel * 255.0) as u8))
}

/// Whether the pixel is the colour, give or take one step that GPUs round differently.
fn is(picture: &RgbaImage, (x, y): (f32, f32), color: [f32; 4]) -> bool {
    let pixel = picture.get_pixel(x as u32, y as u32);
    let color = rgba(color);
    pixel.0.iter().zip(color.0).all(|(a, b)| a.abs_diff(b) <= 1)
}

/// Inside a rectangle, near its top left corner.
fn corner(rect: Rect) -> (f32, f32) {
    (rect.x + 2.0, rect.y + 2.0)
}

/// The pixels of the colour inside a rectangle.
fn count(picture: &RgbaImage, rect: Rect, color: [f32; 4]) -> usize {
    let (x0, y0) = (rect.x as u32, rect.y as u32);
    let (x1, y1) = (x0 + rect.width as u32, y0 + rect.height as u32);
    let inside = |x: &u32, y: &u32| (x0..x1).contains(x) && (y0..y1).contains(y);
    let pixels = picture.enumerate_pixels();
    let pixels = pixels.filter(|(x, y, _)| inside(x, y));
    pixels.filter(|(.., p)| **p == rgba(color)).count()
}

#[test]
fn req_ui_005_a_menu_is_drawn_over_the_scene_where_it_is_laid_out() {
    let mut screen = require_gpu!(Screen::new());
    let menu = menu();
    let entity = screen.add(menu.clone());
    let mut state = MenuState::default();
    state.focus(2);
    screen.renderer.world_mut().insert(entity, state);
    let picture = screen.picture("drawn");

    let layout = layout(&menu, 1.0);
    assert!(is(&picture, corner(layout.panel), RED));
    assert!(is(&picture, corner(layout.items[1]), GREEN));
    assert!(
        is(&picture, corner(layout.items[2]), BLUE),
        "the focused button"
    );
    // Outside the panel, the picture is that of the scene.
    let panel = layout.panel;
    let mut outside = picture.enumerate_pixels().filter(|(x, y, _)| {
        let (x, y) = (*x as f32, *y as f32);
        !(x >= panel.x && y >= panel.y && x < panel.x + panel.width && y < panel.y + panel.height)
    });
    assert!(outside.all(|(x, y, p)| p == screen.empty.get_pixel(x, y)));

    // The text of a button is in its middle.
    let button = layout.items[1];
    let white: Vec<(u32, u32)> = picture
        .enumerate_pixels()
        .filter(|(.., p)| p.0[..3].iter().all(|c| *c > 200))
        .map(|(x, y, _)| (x, y))
        .filter(|(x, y)| button.contains([*x as f32, *y as f32]))
        .collect();
    assert!(white.len() > 30, "{}", white.len());
    let left = white.iter().map(|p| p.0).min().expect("ink") as f32;
    let right = white.iter().map(|p| p.0).max().expect("ink") as f32 + 1.0;
    let middle = button.x + button.width / 2.0;
    assert!(
        (f32::midpoint(left, right) - middle).abs() <= 2.0,
        "{left} {right}"
    );
}

#[test]
fn req_ui_005_a_menu_is_in_front_of_texts_and_of_menus_of_a_lower_order() {
    let mut screen = require_gpu!(Screen::new());
    let text = TextOnScreen::new("HHHHHHHHHHHH")
        .with_look(TextLook::new(80.0).with_color(WHITE))
        .at(ScreenPlace::Center, [0.0; 2])
        .with_order(100);
    let text = screen.renderer.world_mut().spawn(text);
    let mut blue = menu();
    blue.look.panel = BoxLook::new(BLUE);
    let front = screen.add(menu().with_order(2));
    let back = screen.add(blue.with_order(1));
    let picture = screen.picture("in_front");
    let panel = layout(&menu(), 1.0).panel;
    let reds = count(&picture, panel, RED);
    assert!(reds > 1000, "the red menu is in front: {reds}");
    assert_eq!(count(&picture, panel, BLUE), 0);
    screen.clear(&[text, front, back]);
}

#[test]
fn req_ui_002_a_menu_grows_with_the_scale_of_the_display() {
    let mut screen = require_gpu!(Screen::new());
    let small = Menu::new().with_look(menu().look).label(" ");
    screen.add(small.clone());
    let one = screen.picture("scale_1");
    screen
        .renderer
        .world_mut()
        .insert_resource(DisplayScale(2.0));
    let two = screen.picture("scale_2");

    let all = Rect {
        x: 0.0,
        y: 0.0,
        width: WIDTH as f32,
        height: HEIGHT as f32,
    };
    let (one, two) = (count(&one, all, RED), count(&two, all, RED));
    let expected = |scale| {
        let panel = layout(&small, scale).panel;
        (panel.width * panel.height) as usize
    };
    assert_eq!(one, expected(1.0));
    assert_eq!(two, expected(2.0));
    assert_eq!(two, 4 * one);
}

#[test]
fn req_ui_005_a_box_has_its_border_and_its_round_corners() {
    let mut screen = require_gpu!(Screen::new());
    let mut menu = Menu::new().with_look(menu().look).label(" ");
    menu.look.panel = BoxLook::new(RED).with_border(4.0, GREEN).with_corner(20.0);
    screen.add(menu.clone());
    let picture = screen.picture("border");
    let panel = layout(&menu, 1.0).panel;
    let middle = panel.y + panel.height / 2.0;
    assert!(is(&picture, (panel.x + 1.0, middle), GREEN), "the border");
    assert!(is(&picture, (panel.x + 3.0, middle), GREEN), "the border");
    assert!(is(&picture, (panel.x + 6.0, middle), RED), "inside it");
    let corner = (panel.x, panel.y);
    assert_eq!(
        picture.get_pixel(corner.0 as u32, corner.1 as u32),
        screen.empty.get_pixel(corner.0 as u32, corner.1 as u32),
        "outside the round corner"
    );
}

/// REQ-UI-002, criteria 1 and 6: a text that is wider than a button is inside the panel, which
/// is drawn where the layout without a GPU says, and a text that is wider than the screen is
/// broken into lines there.
#[test]
fn req_ui_002_a_long_text_is_inside_its_panel() {
    let mut screen = require_gpu!(Screen::new());
    let hint = "Scroll down or Esc: pause";
    let message = "Cannot load the Archive: the file of the scene is not in the folder of \
                   the game that was started";
    for (name, text, lines) in [("long_label", hint, 1), ("broken_label", message, 3)] {
        let menu = Menu::new()
            .with_look(menu().look)
            .label(text)
            .button("resume", "Resume");
        let entity = screen.add(menu.clone());
        let picture = screen.picture(name);
        let layout = layout(&menu, 1.0);
        let (panel, label) = (layout.panel, layout.items[0]);
        assert!(label.width > 160.0, "{name}: wider than a button");
        assert!(label.width <= 384.0, "{name}: at most 80% of the screen");
        assert_eq!(label.height, (lines as f32 * 16.0 * 1.3).round(), "{name}");
        assert!(panel.x >= 0.0 && panel.x + panel.width <= WIDTH as f32);

        expect_panel(&screen, &picture, panel, name);

        // The text is there, in each line of the label.
        let ink = |line: usize| {
            let row = Rect {
                y: label.y + line as f32 * label.height / lines as f32,
                height: label.height / lines as f32,
                ..label
            };
            count(&picture, row, WHITE)
        };
        for line in 0..lines {
            assert!(ink(line) > 40, "{name}: line {line} has {}", ink(line));
        }
        screen.clear(&[entity]);
    }
}

/// Checks that the panel is drawn from corner to corner of a layout, and nothing outside it.
fn expect_panel(screen: &Screen, picture: &RgbaImage, panel: Rect, name: &str) {
    let far = (panel.x + panel.width - 2.0, panel.y + panel.height - 2.0);
    assert!(
        is(picture, corner(panel), RED) && is(picture, far, RED),
        "{name}: the panel is not at {panel:?}"
    );
    let inside = |x: u32, y: u32| panel.contains([x as f32, y as f32]);
    let mut outside = picture
        .enumerate_pixels()
        .filter(|(x, y, _)| !inside(*x, *y));
    assert!(
        outside.all(|(x, y, p)| p == screen.empty.get_pixel(x, y)),
        "{name}: a text or a box is outside the panel"
    );
}

/// A font of a game, whose characters have different widths, unlike those of the built-in one.
const OTHER_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../vibe-editor/assets/fonts/Inter-Regular.ttf"
);

/// The layout of a menu as the system that finds the cursor makes it: in a world with the
/// plugin of the menus, where the font of the menu is loaded. No renderer is in that world.
fn layout_of_the_input(menu: &Menu) -> MenuLayout {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.add_plugin(UiPlugin);
    let mut names = AssetNames::default();
    let font: Handle<FontFile> = names.handle(OTHER_FONT);
    let bytes = std::fs::read(OTHER_FONT).expect("the file of the font");
    let mut fonts = Assets::<FontFile>::default();
    fonts.insert_with_id(font.id(), FontFile::new(bytes).expect("a font"));
    app.insert_resource(names);
    app.insert_resource(fonts);
    app.world_mut().spawn(menu.clone());
    app.update();
    let area = ScreenArea {
        size: [WIDTH, HEIGHT],
        scale: 1.0,
    };
    let mut texts = app.world_mut().resource_mut::<MenuTexts>();
    MenuLayout::of(menu, area, &mut texts)
}

/// REQ-UI-002, criterion 7: a menu in a font of the game whose text widens its rows is drawn
/// where the system that finds the cursor measures it. The two have their own sets of fonts.
#[test]
fn req_ui_002_a_menu_in_a_font_of_the_game_is_drawn_as_it_is_measured() {
    let mut screen = require_gpu!(Screen::new());
    let mut look = menu().look;
    look.text = look.text.with_font(OTHER_FONT);
    let menu = Menu::new()
        .with_look(look)
        .label("Scroll down or press Esc to pause")
        .button("resume", "Resume");
    screen.add(menu.clone());
    let picture = screen.picture("font_of_the_game");
    let measured = layout_of_the_input(&menu);
    let (panel, label) = (measured.panel, measured.items[0]);
    assert!(label.width > 160.0, "wider than a button: {label:?}");
    // In the built-in font, which a measurer without the fonts of the game has, the same text
    // is much wider: a renderer with another font than the input would draw another panel.
    let built_in = layout(&menu, 1.0).items[0];
    assert!(
        built_in.width - label.width > 20.0,
        "{built_in:?} {label:?}"
    );

    expect_panel(&screen, &picture, panel, "font_of_the_game");
    // The row is as wide as the text: the letters reach from one edge of the label to the
    // other, give or take the empty sides of the first and the last glyph.
    let white = rgba(WHITE);
    let in_label = |x: &u32, y: &u32| label.contains([*x as f32, *y as f32]);
    let letters = picture.enumerate_pixels();
    let letters = letters.filter(|(x, y, p)| in_label(x, y) && **p == white);
    let columns: Vec<f32> = letters.map(|(x, ..)| x as f32).collect();
    let left = columns.iter().copied().fold(f32::INFINITY, f32::min);
    let right = columns.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(left - label.x < 4.0, "{left} in {label:?}");
    assert!(label.x + label.width - right < 5.0, "{right} in {label:?}");
}
