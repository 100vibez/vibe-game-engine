//! The title screen and the pause menu as a player sees them, in a window of 1920 × 1080,
//! where a pixel of the pictures is a square of 6 × 6, the title screen also in one of
//! 3840 × 2160, where it is 12 × 12, and the pause menu in one of 1440 × 810, where it is 4 × 4
//! with a black border around the view. The menus are in the pixels of the view. The pictures
//! are written to `target/sprite-game/` for a look. Without a GPU the tests are skipped, unless
//! `VIBE_REQUIRE_GPU` is set.

use std::sync::{Mutex, OnceLock};

use sprite_game::camera::{Drift, DRIFT_SECONDS};
use sprite_game::field;
use sprite_game::menus::{FoundMessage, HelpLine, PauseMenu, TitleScreen};
use sprite_game::pixel_look::{self, linear, DIM};
use sprite_game::{render_config, ASSETS, VIEW};
use vibe_engine::prelude::*;
use vibe_engine::render::{HeadlessRenderer, ScreenSize};
use vibe_engine::ui::{MenuArea, MenuLayout, MenuTexts, Rect, ScreenArea};

use crate::common::{hold, loaded, on_title, put_hero, tap};

const FULL_HD: ScreenSize = ScreenSize {
    width: 1920,
    height: 1080,
};
const UHD: ScreenSize = ScreenSize {
    width: 3840,
    height: 2160,
};
/// A window in which the view is shown 4 times, from (80, 45), with black around it.
const SMALLER: ScreenSize = ScreenSize {
    width: 1440,
    height: 810,
};

/// The colours of the menus, as the screen shows them.
const LETTERS: [u8; 4] = with_alpha(pixel_look::CREAM);
const SHADOW: [u8; 4] = with_alpha(pixel_look::PLUM);
const LIT: [u8; 4] = with_alpha(pixel_look::STAR);
const LIT_BORDER: [u8; 4] = with_alpha(pixel_look::PALE_STAR);
const LIT_LETTERS: [u8; 4] = with_alpha(pixel_look::RED);
const BORDER: [u8; 4] = with_alpha(pixel_look::LEAF);
const BACK: [u8; 4] = with_alpha(pixel_look::FOREST);

const fn with_alpha([r, g, b]: [u8; 3]) -> [u8; 4] {
    [r, g, b, 255]
}

/// A picture that was drawn, row after row.
struct Picture {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Picture {
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let start = 4 * (y * self.width + x) as usize;
        let mut pixel = [0; 4];
        pixel.copy_from_slice(&self.pixels[start..start + 4]);
        pixel
    }
}

#[test]
fn the_title_screen_while_the_camera_drifts() {
    let mut app = on_title();
    let times = [0.0, DRIFT_SECONDS / 4.0, DRIFT_SECONDS / 2.0];
    for (index, seconds) in times.into_iter().enumerate() {
        app.world_mut().resource_mut::<Drift>().0 = seconds;
        let name = format!("title-screen-{index}-1080p");
        let Some((scene, title)) = draw(&mut app, FULL_HD, &name) else {
            return;
        };
        let letters = expect_title(&mut app, &title, FULL_HD, 6);
        assert!(letters > 20_000, "{name}: {letters} pixels of letters");
        // Around the panels the meadow is seen as it is.
        let card = panel::<TitleScreen>(&mut app, FULL_HD);
        let beside = (card.x as u32 - 12, card.y as u32 + 12);
        let (there, meadow) = (title.at(beside.0, beside.1), scene.at(beside.0, beside.1));
        assert_eq!(there, meadow, "{name}");
    }
}

#[test]
fn the_title_screen_in_a_window_of_3840_by_2160() {
    let mut app = on_title();
    let Some((_, title)) = draw(&mut app, FULL_HD, "title-screen-1080p") else {
        return;
    };
    let small = expect_title(&mut app, &title, FULL_HD, 6);
    let (_, title) = draw(&mut app, UHD, "title-screen-4k").expect("a GPU");
    let large = expect_title(&mut app, &title, UHD, 12);
    // Every pixel of the letters is four times as large.
    assert_eq!(large, 4 * small);
}

/// Checks the title screen with `unit` pixels of the screen to a pixel of the pictures, and
/// gives the number of pixels of its letters.
fn expect_title(app: &mut App, title: &Picture, screen: ScreenSize, unit: u32) -> usize {
    // On the panels only their own colours: the meadow does not show through, and the letters
    // have no blurred pixels.
    let letters = expect_only_menu_colours(title, panel::<TitleScreen>(app, screen));
    expect_only_menu_colours(title, panel::<HelpLine>(app, screen));
    let buttons = layout::<TitleScreen>(app, screen);
    expect_button(title, buttons[1], unit, [LIT_BORDER, LIT, LIT_LETTERS]);
    expect_button(title, buttons[2], unit, [BORDER, SHADOW, LETTERS]);
    letters
}

#[test]
fn the_pause_menu_over_the_meadow() {
    let mut app = loaded();
    hold(&mut app, &["ArrowRight"], 30);
    tap(&mut app, KeyCode::Escape);
    tap(&mut app, KeyCode::ArrowDown);
    let Some((scene, paused)) = draw(&mut app, FULL_HD, "pause-menu-1080p") else {
        return;
    };
    let items = layout::<PauseMenu>(&mut app, FULL_HD);
    let panel = panel::<PauseMenu>(&mut app, FULL_HD);
    // Outside the panel the picture of the meadow stays as it was, half covered by the dark
    // layer; inside it only the colours of the menu.
    for y in 0..paused.height {
        for x in 0..paused.width {
            if panel.contains([x as f32, y as f32]) {
                continue;
            }
            let (pixel, dimmed) = (paused.at(x, y), blend(SHADOW, DIM, scene.at(x, y)));
            assert!(near(pixel, dimmed), "{x}, {y}: {pixel:?}, not {dimmed:?}");
        }
    }
    expect_only_menu_colours(&paused, panel);
    // The border of the panel is one pixel of the pictures: 6 of the screen.
    let (left, top) = (panel.x as u32, panel.y as u32);
    for inside in 0..6 {
        assert_eq!(paused.at(left + inside, top + 40), BORDER);
    }
    assert_eq!(paused.at(left + 6, top + 40), BACK);
    // Restart has the focus, Resume and the way to the title do not.
    expect_button(&paused, items[2], 6, [LIT_BORDER, LIT, LIT_LETTERS]);
    expect_button(&paused, items[1], 6, [BORDER, SHADOW, LETTERS]);
    expect_button(&paused, items[3], 6, [BORDER, SHADOW, LETTERS]);
}

#[test]
fn the_pause_menu_in_a_window_of_1440_by_810() {
    let mut app = loaded();
    hold(&mut app, &["ArrowRight"], 30);
    tap(&mut app, KeyCode::Escape);
    let Some((scene, paused)) = draw(&mut app, SMALLER, "pause-menu-810p") else {
        return;
    };
    // The view is shown from (80, 45) to (1360, 765). The dark layer and the panel are in it:
    // the border around it stays black.
    let view = |x: u32, y: u32| (80..1360).contains(&x) && (45..765).contains(&y);
    for y in 0..paused.height {
        for x in 0..paused.width {
            if !view(x, y) {
                assert_eq!(paused.at(x, y), [0, 0, 0, 255], "{x}, {y}");
                continue;
            }
            // Each pixel of the view is a square of 4 × 4 of one colour.
            let corner = paused.at(x - (x - 80) % 4, y - (y - 45) % 4);
            assert_eq!(paused.at(x, y), corner, "{x}, {y}");
        }
    }
    let panel = panel::<PauseMenu>(&mut app, SMALLER);
    let beside = (panel.x as u32 - 8, panel.y as u32);
    let dimmed = blend(SHADOW, DIM, scene.at(beside.0, beside.1));
    assert!(near(paused.at(beside.0, beside.1), dimmed));
    expect_only_menu_colours(&paused, panel);
    let items = layout::<PauseMenu>(&mut app, SMALLER);
    expect_button(&paused, items[1], 4, [LIT_BORDER, LIT, LIT_LETTERS]);
    expect_button(&paused, items[2], 4, [BORDER, SHADOW, LETTERS]);
}

#[test]
fn the_score_and_the_end_message_in_the_font_of_the_menus() {
    let mut app = loaded();
    hold(&mut app, &["ArrowRight"], 30);
    let Some((_, play)) = draw(&mut app, FULL_HD, "play-1080p") else {
        return;
    };
    let small = expect_score(&play, 6);
    let (_, play) = draw(&mut app, UHD, "play-4k").expect("a GPU");
    assert_eq!(expect_score(&play, 12), 4 * small);

    for star in field::stars() {
        put_hero(&mut app, star);
        hold(&mut app, &[], 1);
    }
    let (_, end) = draw(&mut app, FULL_HD, "all-stars-found-1080p").expect("a GPU");
    let letters = expect_only_menu_colours(&end, panel::<FoundMessage>(&mut app, FULL_HD));
    assert!(letters > 20_000, "{letters} pixels of letters");
}

/// Checks the score in the upper left corner of the view, with `unit` pixels of the screen to
/// a pixel of the pictures: every pixel of the pictures there is a square of one colour, so
/// the letters are as sharp as the meadow. Gives the number of pixels of its letters.
fn expect_score(picture: &Picture, unit: u32) -> usize {
    // "STARS 0 / 12": 12 letters of 6 pixels, 8 high with the shadow, 4 from the corner.
    let (width, height) = (80, 14);
    for y in 0..height * unit {
        for x in 0..width * unit {
            let corner = picture.at(x - x % unit, y - y % unit);
            assert_eq!(picture.at(x, y), corner, "{x}, {y}");
        }
    }
    let letters = (0..height * unit)
        .flat_map(|y| (0..width * unit).map(move |x| (x, y)))
        .filter(|&(x, y)| picture.at(x, y) == LETTERS)
        .count();
    assert!(letters > 100 * (unit * unit) as usize, "{letters}");
    letters
}

/// Checks that a panel shows only the colours of the menus, and gives the number of pixels
/// of its letters.
fn expect_only_menu_colours(picture: &Picture, panel: Rect) -> usize {
    let allowed = [BACK, BORDER, SHADOW, LETTERS, LIT, LIT_BORDER, LIT_LETTERS];
    let mut letters = 0;
    for y in panel.y as u32..(panel.y + panel.height) as u32 {
        for x in panel.x as u32..(panel.x + panel.width) as u32 {
            let pixel = picture.at(x, y);
            assert!(allowed.contains(&pixel), "{pixel:?} at {x}, {y}");
            letters += usize::from(pixel == LETTERS || pixel == LIT_LETTERS);
        }
    }
    letters
}

/// Checks a button: its border of one pixel of the pictures, `unit` pixels of the screen, its
/// colour inside, and letters on it.
fn expect_button(
    picture: &Picture,
    rect: Rect,
    unit: u32,
    [border, inside, letters]: [[u8; 4]; 3],
) {
    let (x, y) = (rect.x as u32, rect.y as u32);
    assert_eq!(picture.at(x, y), border, "the border at {x}, {y}");
    assert_eq!(picture.at(x + unit - 1, y + unit - 1), border);
    let found = picture.at(x + unit + 2, y + unit + 2);
    assert!(
        near(found, inside),
        "inside the button at {x}, {y}: {found:?}"
    );
    let (width, height) = (rect.width as u32, rect.height as u32);
    let on_it = (x..x + width)
        .flat_map(|x| (y..y + height).map(move |y| (x, y)))
        .filter(|&(x, y)| picture.at(x, y) == letters)
        .count();
    let least = 10 * (unit * unit) as usize;
    assert!(
        on_it > least,
        "letters on the button at {x}, {y}: {on_it} pixels"
    );
}

/// A colour with this much alpha over another, mixed in linear light.
fn blend(colour: [u8; 4], alpha: f32, behind: [u8; 4]) -> [u8; 4] {
    let front = linear([colour[0], colour[1], colour[2]], 1.0);
    let back = linear([behind[0], behind[1], behind[2]], 1.0);
    let mix = |i: usize| encode(alpha * front[i] + (1.0 - alpha) * back[i]);
    [mix(0), mix(1), mix(2), 255]
}

/// Whether two colours differ by at most 2 in each channel.
fn near(a: [u8; 4], b: [u8; 4]) -> bool {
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
fn laid_out<C: Component>(app: &mut App, screen: ScreenSize) -> MenuLayout {
    let world = app.world_mut();
    let mut menus = world.query_filtered::<&Menu, With<C>>();
    let menu = menus.iter(world).next().expect("the menu").clone();
    let window = ScreenArea {
        size: [screen.width, screen.height],
        scale: 1.0,
    };
    let view = FixedView::new(VIEW.0, VIEW.1);
    let area = MenuArea::of(menu.units, window, Some(view));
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

fn layout<C: Component>(app: &mut App, screen: ScreenSize) -> Vec<Rect> {
    laid_out::<C>(app, screen).items
}

fn panel<C: Component>(app: &mut App, screen: ScreenSize) -> Rect {
    laid_out::<C>(app, screen).panel
}

/// Draws the game in a window without its menus, and then with them, once the fonts are
/// loaded, and writes the second to `target/sprite-game/`. `None` without a GPU.
fn draw(app: &mut App, screen: ScreenSize, name: &str) -> Option<(Picture, Picture)> {
    app.world_mut().insert_resource(screen);
    app.update();
    let mut renderer = renderer_with(app, screen)?;
    let scene = settled(&mut renderer, None);
    copy_menus(app.world_mut(), renderer.world_mut());
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/sprite-game");
    std::fs::create_dir_all(folder).expect("a folder for the pictures");
    let file = format!("{folder}/{name}.png");
    let shown = settled(&mut renderer, Some(&file));
    Some((scene, shown))
}

/// The picture once it stays the same: the fonts are read on other threads. With a file, the
/// picture is written to it.
fn settled(renderer: &mut HeadlessRenderer, file: Option<&str>) -> Picture {
    let mut last = renderer.render(1).expect("a picture");
    let mut same = 0;
    for _ in 0..400 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        let next = renderer.render(1).expect("a picture");
        same = if next == last { same + 1 } else { 0 };
        last = next;
        if same < 10 {
            continue;
        }
        if let Some(file) = file {
            last.save(file).expect("the picture is written");
        }
        let (width, height) = last.dimensions();
        let pixels = last.into_raw();
        return Picture {
            width,
            height,
            pixels,
        };
    }
    panic!("the picture does not settle");
}

/// Keeps the GPU driver loaded until this test program ends. Every test calls it before it
/// opens the GPU.
///
/// The Vulkan loader loads the driver with the first instance and unloads it with the last.
/// `cargo test` runs the tests in threads of one process, and that process could crash when
/// two tests opened their instances at the same time (#523, #1003). While one renderer stays
/// open, the driver stays loaded; the first call makes it while the others wait.
fn keep_driver_loaded() {
    static DRIVER: OnceLock<Mutex<Option<HeadlessRenderer>>> = OnceLock::new();
    DRIVER.get_or_init(|| {
        let nothing = SceneDocument::new("driver");
        Mutex::new(HeadlessRenderer::new(nothing, render_config(), 1, 1).ok())
    });
}

/// A renderer of a window of this size, with what the game shows; `None` without a GPU.
fn renderer_with(app: &mut App, screen: ScreenSize) -> Option<HeadlessRenderer> {
    keep_driver_loaded();
    let nothing = SceneDocument::new("sprite-game");
    let renderer = HeadlessRenderer::new(nothing, render_config(), screen.width, screen.height);
    let mut renderer = match renderer {
        Ok(renderer) => renderer,
        Err(err) if std::env::var_os("VIBE_REQUIRE_GPU").is_none() => {
            eprintln!("skipped, no GPU: {err}");
            return None;
        }
        Err(err) => panic!("no renderer: {err}"),
    };
    let world = renderer.world_mut();
    world.insert_resource(AssetRoot::new(ASSETS));
    copy_shown(app.world_mut(), world);
    Some(renderer)
}

/// Copies the camera, the layer of the ground, the sprites and the texts into the world of the
/// renderer, which runs no systems of the game.
fn copy_shown(from: &mut World, to: &mut World) {
    let mut cameras = from.query::<(&Transform, &Camera, &PixelArtView)>();
    for (place, camera, view) in cameras.iter(from) {
        to.spawn((*place, camera.clone(), *view));
    }
    let mut layers = from.query::<(&Transform, &TileLayer)>();
    for (place, layer) in layers.iter(from) {
        to.spawn((*place, layer.clone()));
    }
    let mut sprites = from.query::<(&Transform, &Sprite)>();
    for (place, sprite) in sprites.iter(from) {
        to.spawn((*place, sprite.clone()));
    }
    let mut texts = from.query::<&TextOnScreen>();
    for text in texts.iter(from) {
        to.spawn(text.clone());
    }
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
