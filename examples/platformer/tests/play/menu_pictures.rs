//! The title screen and the pause menu as a player sees them, in a window of 1920 × 1080,
//! where a pixel of the pictures is a square of 4 × 4. The pictures are written to
//! `target/platformer/` for a look. Without a GPU the test is skipped, unless
//! `VIBE_REQUIRE_GPU` is set.

use image::{Rgba, RgbaImage};
use platformer::menus::{PauseMenu, TitleScreen};
use platformer::pixel_look::linear;
use vibe_engine::prelude::*;
use vibe_engine::render::{HeadlessRenderer, ScreenSize};
use vibe_engine::ui::{MenuLayout, Rect, ScreenArea};

use crate::common::{hold, loaded, on_title, tap};
use crate::picture::{folder, renderer_with};

const WINDOW: ScreenSize = ScreenSize {
    width: 1920,
    height: 1080,
};

/// The colours of the menus, as the screen shows them.
const LETTERS: Rgba<u8> = Rgba([244, 244, 244, 255]);
const SHADOW: Rgba<u8> = Rgba([26, 28, 44, 255]);
const LIT: Rgba<u8> = Rgba([177, 62, 83, 255]);
const LIT_LETTERS: Rgba<u8> = Rgba([255, 205, 117, 255]);
const BORDER: Rgba<u8> = Rgba([86, 108, 134, 255]);

#[test]
fn the_title_screen() {
    let mut app = on_title();
    let Some((scene, title)) = draw(&mut app, "title-screen") else {
        return;
    };
    // The name and the line of help: every pixel is the scene, a letter or its shadow, so
    // the letters have no blurred edges.
    let (mut letters, mut shadow) = (0, 0);
    for (x, y, pixel) in title.enumerate_pixels() {
        if (400..=900).contains(&y) || *pixel == *scene.get_pixel(x, y) {
            continue;
        }
        match *pixel {
            LETTERS => letters += 1,
            SHADOW => shadow += 1,
            other => panic!("a blurred pixel at {x}, {y}: {other:?}"),
        }
    }
    assert!(letters > 5000 && shadow > 2000, "{letters} {shadow}");
    let buttons = layout::<TitleScreen>(&mut app);
    expect_button(&title, buttons[0], LIT, LIT_LETTERS);
    expect_button(
        &title,
        buttons[1],
        blend(SHADOW, &scene, buttons[1]),
        LETTERS,
    );
    // The menu has no panel: beside the buttons the scene is seen.
    let beside = (buttons[0].x as u32 - 8, buttons[0].y as u32 + 8);
    assert_eq!(
        title.get_pixel(beside.0, beside.1),
        scene.get_pixel(beside.0, beside.1)
    );
}

#[test]
fn the_pause_menu_over_the_level() {
    let mut app = loaded();
    hold(&mut app, &["ArrowRight"], 50);
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::ArrowDown);
    let Some((scene, paused)) = draw(&mut app, "pause-menu") else {
        return;
    };
    let items = layout::<PauseMenu>(&mut app);
    let panel = panel::<PauseMenu>(&mut app);
    // Outside the panel the picture of the level stays as it was.
    for (x, y, pixel) in paused.enumerate_pixels() {
        if !panel.contains([x as f32, y as f32]) {
            assert_eq!(pixel, scene.get_pixel(x, y), "{x}, {y}");
        }
    }
    // The border of the panel is one pixel of the pictures: 4 of the screen.
    let (left, top) = (panel.x as u32, panel.y as u32);
    for inside in 0..4 {
        assert_eq!(*paused.get_pixel(left + inside, top + 40), BORDER);
    }
    assert_ne!(*paused.get_pixel(left + 4, top + 40), BORDER);
    // Restart has the focus, Resume and the way to the title do not.
    expect_button(&paused, items[2], LIT, LIT_LETTERS);
    assert_ne!(
        *paused.get_pixel(items[1].x as u32 + 8, items[1].y as u32 + 8),
        LIT
    );
    assert_ne!(
        *paused.get_pixel(items[3].x as u32 + 8, items[3].y as u32 + 8),
        LIT
    );
}

/// Checks a button: its border of 4 pixels, its colour inside, and letters on it.
fn expect_button(picture: &RgbaImage, rect: Rect, inside: Rgba<u8>, letters: Rgba<u8>) {
    let (x, y) = (rect.x as u32, rect.y as u32);
    let border = *picture.get_pixel(x, y);
    assert_eq!(*picture.get_pixel(x + 3, y + 3), border);
    let found = *picture.get_pixel(x + 6, y + 6);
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
    assert!(
        on_it > 300,
        "letters on the button at {x}, {y}: {on_it} pixels"
    );
}

/// The fill of a button that is not lit, over the scene: 90 % of the dark colour.
fn blend(colour: Rgba<u8>, scene: &RgbaImage, rect: Rect) -> Rgba<u8> {
    let behind = scene.get_pixel(rect.x as u32 + 6, rect.y as u32 + 6);
    let dark = linear([colour[0], colour[1], colour[2]], 1.0);
    let back = linear([behind[0], behind[1], behind[2]], 1.0);
    let mix = |i: usize| encode(0.9 * dark[i] + 0.1 * back[i]);
    Rgba([mix(0), mix(1), mix(2), 255])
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

/// The menu with a component, laid out in [`WINDOW`].
fn laid_out<C: Component>(app: &mut App) -> MenuLayout {
    let world = app.world_mut();
    let mut menus = world.query_filtered::<&Menu, With<C>>();
    let menu = menus.iter(world).next().expect("the menu");
    let area = ScreenArea {
        size: [WINDOW.width, WINDOW.height],
        scale: 1.0,
    };
    MenuLayout::of(menu, area)
}

fn layout<C: Component>(app: &mut App) -> Vec<Rect> {
    laid_out::<C>(app).items
}

fn panel<C: Component>(app: &mut App) -> Rect {
    laid_out::<C>(app).panel
}

/// Draws the game in a window of [`WINDOW`] without its menus and texts, and then with them,
/// once the font is loaded, and writes both to `target/platformer/`. `None` without a GPU.
fn draw(app: &mut App, name: &str) -> Option<(RgbaImage, RgbaImage)> {
    app.world_mut().insert_resource(WINDOW);
    app.update();
    let mut renderer = renderer_with(app, (WINDOW.width, WINDOW.height))?;
    let scene = renderer.render(1).expect("a picture");
    copy_menus(app.world_mut(), renderer.world_mut());
    let shown = settled(&mut renderer);
    let folder = folder();
    std::fs::create_dir_all(&folder).expect("a folder for the pictures");
    let file = folder.join(format!("{name}-1080p.png"));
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

/// Copies the menus with their state, and the texts, that are shown.
fn copy_menus(from: &mut World, to: &mut World) {
    let mut menus = from.query::<(&Menu, Option<&MenuState>)>();
    for (menu, state) in menus.iter(from) {
        if menu.visible {
            to.spawn((menu.clone(), state.copied().unwrap_or_default()));
        }
    }
    let mut texts = from.query::<&TextOnScreen>();
    for text in texts.iter(from) {
        if text.visible {
            to.spawn(text.clone());
        }
    }
}
