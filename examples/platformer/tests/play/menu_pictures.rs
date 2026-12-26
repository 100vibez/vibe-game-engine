//! The title screen and the pause menu as a player sees them, in a window of 1920 × 1080,
//! where a pixel of the pictures is a square of 4 × 4, and the title screen also in one of
//! 1440 × 810, where it is 3 × 3. The menus are in the pixels of the view. The pictures are
//! written to `target/platformer/` for a look. Without a GPU the test is skipped, unless
//! `VIBE_REQUIRE_GPU` is set.

use image::{Rgba, RgbaImage};
use platformer::camera::{Drift, DRIFT_SECONDS};
use platformer::menus::{ClearedMessage, HelpLine, PauseMenu, TitleScreen};
use platformer::mode::Mode;
use platformer::pixel_look::{linear, DIM};
use platformer::player::FLAG;
use platformer::VIEW;
use vibe_engine::prelude::*;
use vibe_engine::render::{HeadlessRenderer, ScreenSize};
use vibe_engine::ui::{MenuArea, MenuLayout, MenuTexts, Rect, ScreenArea};

use crate::common::{hold, loaded, mode, on_title, put_player, tap};
use crate::picture::{folder, renderer_with};

const WINDOW: ScreenSize = ScreenSize {
    width: 1920,
    height: 1080,
};
const SMALLER: ScreenSize = ScreenSize {
    width: 1440,
    height: 810,
};

/// The colours of the menus, as the screen shows them.
const LETTERS: Rgba<u8> = Rgba([244, 244, 244, 255]);
const SHADOW: Rgba<u8> = Rgba([26, 28, 44, 255]);
const LIT: Rgba<u8> = Rgba([177, 62, 83, 255]);
const LIT_LETTERS: Rgba<u8> = Rgba([255, 205, 117, 255]);
const BORDER: Rgba<u8> = Rgba([86, 108, 134, 255]);
const BACK: Rgba<u8> = Rgba([51, 60, 87, 255]);

#[test]
fn the_title_screen_while_the_camera_drifts() {
    let mut app = on_title();
    let times = [0.0, DRIFT_SECONDS / 4.0, DRIFT_SECONDS / 2.0];
    for (index, seconds) in times.into_iter().enumerate() {
        app.world_mut().resource_mut::<Drift>().0 = seconds;
        let name = format!("title-screen-{index}");
        let Some((scene, title)) = draw(&mut app, WINDOW, &name) else {
            return;
        };
        let letters = expect_title(&mut app, &title, WINDOW);
        assert!(letters > 4000, "{name}: {letters} pixels of letters");
        // Around the panels the level is seen as it is.
        let card = panel::<TitleScreen>(&mut app, WINDOW);
        let beside = (card.x as u32 - 8, card.y as u32 + 8);
        let (there, level) = (
            title.get_pixel(beside.0, beside.1),
            scene.get_pixel(beside.0, beside.1),
        );
        assert_eq!(there, level, "{name}");
    }
}

#[test]
fn the_title_screen_in_a_window_of_1440_by_810() {
    let mut app = on_title();
    let Some((_, large)) = draw(&mut app, WINDOW, "title-screen-0") else {
        return;
    };
    let (_, small) = draw(&mut app, SMALLER, "title-screen-0").expect("a GPU");
    let large = expect_title(&mut app, &large, WINDOW);
    // Every pixel of the letters is 3 × 3 pixels of the screen, not 4 × 4.
    assert_eq!(9 * large, 16 * expect_title(&mut app, &small, SMALLER));
}

/// Checks the title screen in a window: every pixel of the pictures is a square of one
/// colour, on the panels only their own colours, so the level does not show through and the
/// letters have no blurred pixels, and the buttons. Gives the number of pixels of letters.
fn expect_title(app: &mut App, title: &RgbaImage, window: ScreenSize) -> usize {
    expect_whole_pixels(title, window);
    let card = panel::<TitleScreen>(app, window);
    let letters = expect_only_menu_colours(title, card);
    expect_only_menu_colours(title, panel::<HelpLine>(app, window));
    let buttons = layout::<TitleScreen>(app, window);
    let unit = unit_of(window);
    expect_button(title, buttons[1], unit, [LIT, LIT_LETTERS]);
    expect_button(title, buttons[2], unit, [SHADOW, LETTERS]);
    letters
}

/// How many pixels of the screen a pixel of the pictures is in a window.
fn unit_of(window: ScreenSize) -> u32 {
    (window.width / VIEW.0).min(window.height / VIEW.1)
}

/// Checks that each pixel of the view is a square of pixels of the screen of one colour. The
/// view fills these windows.
fn expect_whole_pixels(picture: &RgbaImage, window: ScreenSize) {
    let unit = unit_of(window);
    for (x, y, pixel) in picture.enumerate_pixels() {
        let corner = picture.get_pixel(x - x % unit, y - y % unit);
        assert_eq!(pixel, corner, "{x}, {y}");
    }
}

#[test]
fn the_pause_menu_over_the_level() {
    let mut app = loaded();
    hold(&mut app, &["ArrowRight"], 50);
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::ArrowDown);
    let Some((scene, paused)) = draw(&mut app, WINDOW, "pause-menu") else {
        return;
    };
    expect_whole_pixels(&paused, WINDOW);
    let items = layout::<PauseMenu>(&mut app, WINDOW);
    let panel = panel::<PauseMenu>(&mut app, WINDOW);
    // Outside the panel the picture of the level stays as it was, half covered by the dark
    // layer; inside it only the colours of the menu.
    for (x, y, pixel) in paused.enumerate_pixels() {
        if !panel.contains([x as f32, y as f32]) {
            let dimmed = blend(SHADOW, DIM, *scene.get_pixel(x, y));
            assert!(near(*pixel, dimmed), "{x}, {y}: {pixel:?}, not {dimmed:?}");
        }
    }
    expect_only_menu_colours(&paused, panel);
    // The border of the panel is one pixel of the pictures: 4 of the screen.
    let (left, top) = (panel.x as u32, panel.y as u32);
    for inside in 0..4 {
        assert_eq!(*paused.get_pixel(left + inside, top + 40), BORDER);
    }
    assert_eq!(*paused.get_pixel(left + 4, top + 40), BACK);
    // Restart has the focus, Resume and the way to the title do not.
    expect_button(&paused, items[2], 4, [LIT, LIT_LETTERS]);
    expect_button(&paused, items[1], 4, [SHADOW, LETTERS]);
    expect_button(&paused, items[3], 4, [SHADOW, LETTERS]);
}

/// The message after the flag is wider than a button of its look, in the font of the game:
/// its panel follows the text (REQ-UI-002, criteria 1 and 7; before issue #1300 the text was
/// wider than its panel). The picture has the panel where the layout without a GPU says.
#[test]
fn the_message_after_the_flag_is_inside_its_panel() {
    let mut app = loaded();
    put_player(&mut app, Vec2::new(FLAG - 2.0, 4.5));
    hold(&mut app, &["ArrowRight"], 30);
    assert_eq!(mode(&app), Mode::Cleared);
    let Some((scene, shown)) = draw(&mut app, WINDOW, "cleared-message") else {
        return;
    };
    expect_whole_pixels(&shown, WINDOW);
    let rows = layout::<ClearedMessage>(&mut app, WINDOW);
    let panel = panel::<ClearedMessage>(&mut app, WINDOW);
    // A button of this look is 104 pixels of the pictures wide, 416 of the screen.
    assert!(rows[0].width > 416.0, "{rows:?}");
    let letters = expect_only_menu_colours(&shown, panel);
    assert!(letters > 4000, "{letters} pixels of letters");
    // Its border of one pixel of the pictures is at the edges of that panel.
    let (left, top) = (panel.x as u32, panel.y as u32);
    let right = left + panel.width as u32;
    for inside in 0..4 {
        assert_eq!(*shown.get_pixel(left + inside, top + 20), BORDER);
        assert_eq!(*shown.get_pixel(right - 1 - inside, top + 20), BORDER);
    }
    // Beside the panel the level is as it was: no letter stands out of it.
    for (x, y, pixel) in shown.enumerate_pixels() {
        if !panel.contains([x as f32, y as f32]) {
            let level = *scene.get_pixel(x, y);
            assert!(near(*pixel, level), "{x}, {y}: {pixel:?}, not {level:?}");
        }
    }
}

/// Checks that a panel shows only the colours of the menus, and gives the number of pixels
/// of its letters.
fn expect_only_menu_colours(picture: &RgbaImage, panel: Rect) -> usize {
    let allowed = [BACK, BORDER, SHADOW, LETTERS, LIT, LIT_LETTERS];
    let mut letters = 0;
    for y in panel.y as u32..(panel.y + panel.height) as u32 {
        for x in panel.x as u32..(panel.x + panel.width) as u32 {
            let pixel = *picture.get_pixel(x, y);
            assert!(allowed.contains(&pixel), "{pixel:?} at {x}, {y}");
            letters += usize::from(pixel == LETTERS || pixel == LIT_LETTERS);
        }
    }
    letters
}

/// Checks a button: its border of one pixel of the pictures, `unit` pixels of the screen, its
/// colour inside, and letters on it.
fn expect_button(picture: &RgbaImage, rect: Rect, unit: u32, [inside, letters]: [Rgba<u8>; 2]) {
    let (x, y) = (rect.x as u32, rect.y as u32);
    let border = *picture.get_pixel(x, y);
    assert_eq!(*picture.get_pixel(x + unit - 1, y + unit - 1), border);
    assert_ne!(*picture.get_pixel(x + unit, y + unit), border);
    let found = *picture.get_pixel(x + unit + 2, y + unit + 2);
    let near = (0..3).all(|i| found[i].abs_diff(inside[i]) <= 2);
    assert!(
        near,
        "inside the button at {x}, {y}: {found:?}, not {inside:?}"
    );
    let (width, height) = (rect.width as u32, rect.height as u32);
    let on_it = (x..x + width)
        .flat_map(|x| (y..y + height).map(move |y| (x, y)))
        .filter(|&(x, y)| *picture.get_pixel(x, y) == letters)
        .count();
    let least = 18 * (unit * unit) as usize;
    assert!(
        on_it > least,
        "letters on the button at {x}, {y}: {on_it} pixels"
    );
}

/// A colour with this much alpha over another, mixed in linear light.
fn blend(colour: Rgba<u8>, alpha: f32, behind: Rgba<u8>) -> Rgba<u8> {
    let front = linear([colour[0], colour[1], colour[2]], 1.0);
    let back = linear([behind[0], behind[1], behind[2]], 1.0);
    let mix = |i: usize| encode(alpha * front[i] + (1.0 - alpha) * back[i]);
    Rgba([mix(0), mix(1), mix(2), 255])
}

/// Whether two colours differ by at most 2 in each channel.
fn near(a: Rgba<u8>, b: Rgba<u8>) -> bool {
    (0..3).all(|i| a[i].abs_diff(b[i]) <= 2)
}

/// A linear colour as the screen stores it.
fn encode(value: f32) -> u8 {
    let value = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (value * 255.0).round() as u8
}

/// The menu with a component, laid out in the view and shown in a window, in pixels of the
/// window.
fn laid_out<C: Component>(app: &mut App, window: ScreenSize) -> MenuLayout {
    let world = app.world_mut();
    let mut menus = world.query_filtered::<&Menu, With<C>>();
    let menu = menus.iter(world).next().expect("the menu").clone();
    let screen = ScreenArea {
        size: [window.width, window.height],
        scale: 1.0,
    };
    let view = FixedView::new(VIEW.0, VIEW.1);
    let area = MenuArea::of(menu.units, screen, Some(view));
    let mut texts = world.resource_mut::<MenuTexts>();
    let layout = MenuLayout::of(&menu, area.screen, &mut texts);
    MenuLayout {
        panel: area.to_window(layout.panel),
        items: layout
            .items
            .into_iter()
            .map(|r| area.to_window(r))
            .collect(),
    }
}

fn layout<C: Component>(app: &mut App, window: ScreenSize) -> Vec<Rect> {
    laid_out::<C>(app, window).items
}

fn panel<C: Component>(app: &mut App, window: ScreenSize) -> Rect {
    laid_out::<C>(app, window).panel
}

/// Draws the game in a window without its menus, and then with them, once the font is loaded,
/// and writes the second to `target/platformer/`. `None` without a GPU.
fn draw(app: &mut App, window: ScreenSize, name: &str) -> Option<(RgbaImage, RgbaImage)> {
    app.world_mut().insert_resource(window);
    app.update();
    let mut renderer = renderer_with(app, (window.width, window.height))?;
    let scene = renderer.render(1).expect("a picture");
    copy_menus(app.world_mut(), renderer.world_mut());
    let shown = settled(&mut renderer);
    let folder = folder();
    std::fs::create_dir_all(&folder).expect("a folder for the pictures");
    let file = folder.join(format!("{name}-{}p.png", window.height));
    shown.save(file).expect("the picture is written");
    Some((scene, shown))
}

/// The picture once it stays the same: the font is read on other threads.
fn settled(renderer: &mut HeadlessRenderer) -> RgbaImage {
    let mut last = renderer.render(1).expect("a picture");
    let mut same = 0;
    for _ in 0..400 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        let next = renderer.render(1).expect("a picture");
        same = if next == last { same + 1 } else { 0 };
        last = next;
        if same == 10 {
            return last;
        }
    }
    panic!("the picture does not settle");
}

/// Copies the menus that are shown, with their state.
fn copy_menus(from: &mut World, to: &mut World) {
    let mut menus = from.query::<(&Menu, Option<&MenuState>)>();
    for (menu, state) in menus.iter(from) {
        if menu.visible {
            to.spawn((menu.clone(), state.copied().unwrap_or_default()));
        }
    }
}
