//! Text at a place on the screen (REQ-TEXT-005).
//!
//! Each test draws a picture without text first. The pixels that a text changed are its
//! pixels, whatever the scene behind it looks like.

use image::{Rgba, RgbaImage};

use crate::common::*;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Vec3, Vec4};
use vibe_engine::render::{DisplayScale, HeadlessRenderer};
use vibe_engine::renderer::{
    RenderConfig, ScreenPlace, TextAlign, TextLook, TextOnScreen, Tonemapping,
};

const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);
const GREEN: Rgba<u8> = Rgba([0, 255, 0, 255]);
const BLUE: Rgba<u8> = Rgba([0, 0, 255, 255]);

/// A font whose characters have different widths, unlike those of the built-in one.
const OTHER_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../vibe-editor/assets/fonts/Inter-Regular.ttf"
);

/// The colour of a pixel as a text asks for it. The colours used are 0 or 1, which are the
/// same in linear light and on the screen.
fn linear(color: Rgba<u8>) -> Vec4 {
    Vec4::from_array(color.0.map(|channel| f32::from(channel) / 255.0))
}

/// The box around the pixels of a text. `right` and `bottom` are the first ones after it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ink {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

impl Ink {
    fn around(pixels: impl Iterator<Item = (u32, u32)>) -> Option<Self> {
        pixels.fold(None, |ink: Option<Self>, (x, y)| {
            let (x, y) = (x as i32, y as i32);
            let ink = ink.unwrap_or(Self {
                left: x,
                top: y,
                right: x,
                bottom: y,
            });
            Some(Self {
                left: ink.left.min(x),
                top: ink.top.min(y),
                right: ink.right.max(x + 1),
                bottom: ink.bottom.max(y + 1),
            })
        })
    }

    fn width(&self) -> i32 {
        self.right - self.left
    }

    fn height(&self) -> i32 {
        self.bottom - self.top
    }

    /// Both corners, for comparing every edge at once.
    fn edges(&self) -> [i32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }
}

fn near(a: i32, b: i32, by: i32) -> bool {
    (a - b).abs() <= by
}

/// The pixels with exactly this colour.
fn pixels_of(picture: &RgbaImage, color: Rgba<u8>) -> Vec<(u32, u32)> {
    let pixels = picture.enumerate_pixels();
    let pixels = pixels.filter(|(.., pixel)| **pixel == color);
    pixels.map(|(x, y, _)| (x, y)).collect()
}

/// Whether all these pixels are white, or nearly: at the edge of a glyph a little of what is
/// behind it is seen.
fn are_white(picture: &RgbaImage, pixels: &[(u32, u32)]) -> bool {
    let white = |(x, y): &(u32, u32)| picture.get_pixel(*x, *y).0.iter().all(|c| *c > 230);
    !pixels.is_empty() && pixels.iter().all(white)
}

/// A renderer, and what it draws without a text.
struct Screen {
    renderer: HeadlessRenderer,
    empty: RgbaImage,
}

impl Screen {
    /// A grey floor in the sun.
    fn new(config: &RenderConfig) -> Option<Self> {
        let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.0, 6.0), Vec3::ZERO);
        scene.sun(sun_light());
        let mut renderer = scene.renderer(config)?;
        let empty = renderer.render(1).expect("frame should render");
        Some(Self { renderer, empty })
    }

    fn add(&mut self, text: TextOnScreen) -> Entity {
        self.renderer.world_mut().spawn(text)
    }

    fn change(&mut self, entity: Entity, change: impl FnOnce(&mut TextOnScreen)) {
        let world = self.renderer.world_mut();
        let mut text = world.get_mut::<TextOnScreen>(entity).expect("the text");
        change(&mut text);
    }

    fn scale(&mut self, scale: f32) {
        self.renderer
            .world_mut()
            .insert_resource(DisplayScale(scale));
    }

    /// Changes the size, and draws the picture without texts again. No text may be there.
    fn resize(&mut self, width: u32, height: u32) {
        self.renderer.resize(width, height);
        self.empty = self.picture();
    }

    fn picture(&mut self) -> RgbaImage {
        self.renderer.render(1).expect("frame should render")
    }

    /// The picture, which is also written to a file for review.
    fn saved(&mut self, name: &str) -> RgbaImage {
        let picture = self.picture();
        let folder = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("../render-tests");
        std::fs::create_dir_all(&folder).expect("create image directory");
        let file = folder.join(format!("screen_text_{name}.png"));
        picture.save(file).expect("save image");
        picture
    }

    /// Where the picture differs from the one without texts. `None` when no text is seen.
    fn ink_of(&self, picture: &RgbaImage) -> Option<Ink> {
        let differ = |x: &u32, y: &u32| picture.get_pixel(*x, *y) != self.empty.get_pixel(*x, *y);
        let pixels = picture.enumerate_pixels().map(|(x, y, _)| (x, y));
        Ink::around(pixels.filter(|(x, y)| differ(x, y)))
    }

    fn seen(&mut self) -> Option<Ink> {
        let picture = self.picture();
        self.ink_of(&picture)
    }

    /// Where a text is drawn when it is the only one.
    fn ink(&mut self, text: TextOnScreen) -> Ink {
        let entity = self.add(text);
        let ink = self.seen().expect("the text is seen");
        self.remove(entity);
        ink
    }

    /// The pixels with exactly the colour, when a text is the only one.
    fn solid(&mut self, text: TextOnScreen, color: Rgba<u8>) -> Vec<(u32, u32)> {
        let entity = self.add(text);
        let picture = self.picture();
        self.remove(entity);
        pixels_of(&picture, color)
    }

    fn remove(&mut self, entity: Entity) {
        assert!(self.renderer.world_mut().despawn(entity));
    }
}

fn screen() -> Option<Screen> {
    Screen::new(&RenderConfig::default())
}

fn centered(text: &str, look: TextLook) -> TextOnScreen {
    TextOnScreen::new(text)
        .with_look(look)
        .at(ScreenPlace::Center, [0.0; 2])
}

#[test]
fn req_text_005_1_text_size_and_colour_are_those_of_the_component() {
    let mut screen = require_gpu!(screen());
    let small = screen.ink(centered("HHH", TextLook::new(20.0)));
    let large = screen.ink(centered("HHH", TextLook::new(60.0)));
    assert!(
        near(large.height(), 3 * small.height(), 3),
        "{small:?} {large:?}"
    );
    assert!(
        near(large.width(), 3 * small.width(), 4),
        "{small:?} {large:?}"
    );

    let longer = screen.ink(centered("HHHHHH", TextLook::new(20.0)));
    assert!(
        longer.width() > small.width() * 19 / 10,
        "{small:?} {longer:?}"
    );
    let two_lines = screen.ink(centered("HHH\nHHH", TextLook::new(20.0)));
    assert_eq!(
        two_lines.height(),
        small.height() + 26,
        "a line is 1.3 times the size"
    );

    for color in [RED, GREEN, WHITE] {
        let look = TextLook::new(60.0).with_color(linear(color));
        assert!(screen.solid(centered("HHH", look), color).len() > 500);
    }
}

#[test]
fn req_text_005_1_lines_break_at_the_width_and_are_aligned() {
    let mut screen = require_gpu!(screen());
    let text = "HHHH HH HHH";
    let wide = screen.ink(centered(text, TextLook::new(20.0)));
    let narrow = TextLook::new(20.0).with_width(60.0);
    let broken = screen.ink(centered(text, narrow.clone()));
    assert_eq!(broken.height(), wide.height() + 2 * 26, "three lines");
    assert!(
        broken.width() <= 60 && wide.width() > 100,
        "{wide:?} {broken:?}"
    );

    // The second line is the short one: "HH" in a width of 60.
    let mut second_line = |align: TextAlign| {
        let place = TextOnScreen::new(text).at(ScreenPlace::TopLeft, [100.0, 100.0]);
        let entity = screen.add(place.with_look(narrow.clone().with_align(align)));
        let picture = screen.saved(&format!("align_{align:?}"));
        screen.remove(entity);
        let pixels = picture.enumerate_pixels().map(|(x, y, _)| (x, y));
        let changed = pixels.filter(|(x, y)| {
            (126..152).contains(y) && picture.get_pixel(*x, *y) != screen.empty.get_pixel(*x, *y)
        });
        Ink::around(changed).expect("the line is seen")
    };
    let left = second_line(TextAlign::Left);
    let center = second_line(TextAlign::Center);
    let right = second_line(TextAlign::Right);
    assert!((100..104).contains(&left.left), "{left:?}");
    assert!((156..=160).contains(&right.right), "{right:?}");
    let middle = center.left + center.width() / 2;
    assert!(near(middle, 130, 2), "{center:?}");
}

#[test]
fn req_text_005_1_the_font_is_a_file_and_a_missing_one_is_replaced() {
    let mut screen = require_gpu!(screen());
    let look = TextLook::new(40.0);
    // In the built-in font every character is as wide as every other.
    let built_in = screen.ink(centered("iiiiiiii", look.clone()));
    let other = screen.ink(centered("iiiiiiii", look.clone().with_font(OTHER_FONT)));
    assert!(
        other.width() < built_in.width() * 2 / 3,
        "{built_in:?} {other:?}"
    );

    let missing = look.clone().with_font("fonts/does_not_exist.ttf");
    assert_eq!(screen.ink(centered("iiiiiiii", missing)), built_in);
    let not_a_font = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let not_a_font = look.with_font(not_a_font);
    assert_eq!(screen.ink(centered("iiiiiiii", not_a_font)), built_in);
}

const PLACES: [ScreenPlace; 9] = [
    ScreenPlace::TopLeft,
    ScreenPlace::Top,
    ScreenPlace::TopRight,
    ScreenPlace::Left,
    ScreenPlace::Center,
    ScreenPlace::Right,
    ScreenPlace::BottomLeft,
    ScreenPlace::Bottom,
    ScreenPlace::BottomRight,
];

/// How far each edge of the text is from the place, in a picture of a size.
fn from_place(ink: Ink, place: ScreenPlace, (width, height): (u32, u32)) -> [i32; 4] {
    let [x, y] = place.fractions();
    let x = (x * width as f32) as i32;
    let y = (y * height as f32) as i32;
    [ink.left - x, ink.top - y, ink.right - x, ink.bottom - y]
}

#[test]
fn req_text_005_2_text_stays_at_its_place_when_the_size_changes() {
    let mut screen = require_gpu!(screen());
    let at = |place, offset| {
        TextOnScreen::new("HHHH")
            .with_look(TextLook::new(20.0))
            .at(place, offset)
    };
    let sizes = [(WIDTH, HEIGHT), (640, 400), (300, 500)];
    let mut seen = Vec::new();
    for (width, height) in sizes {
        screen.resize(width, height);
        for place in PLACES {
            let ink = screen.ink(at(place, [0.0; 2]));
            seen.push(from_place(ink, place, (width, height)));
            // To the right and down, at every place.
            let moved = screen.ink(at(place, [-7.0, 5.0]));
            let by = [-7, 5, -7, 5];
            let expected: Vec<i32> = ink.edges().iter().zip(by).map(|(a, b)| a + b).collect();
            let expected_ink = expected.as_slice();
            // The part that left the screen is not seen.
            if ink.left >= 7 && ink.bottom + 5 <= height as i32 {
                assert_eq!(moved.edges(), expected_ink, "{place:?}");
            }
        }
    }
    let (first, others) = seen.split_at(PLACES.len());
    for (index, edges) in others.iter().enumerate() {
        let before = first[index % PLACES.len()];
        assert_eq!(*edges, before, "{:?}", PLACES[index % PLACES.len()]);
    }
    for (place, [left, top, right, bottom]) in PLACES.iter().zip(first) {
        // The box around the text is 48 by 26; its glyphs do not fill it.
        let [x, y] = place.fractions();
        let (x, y) = ((x * 48.0) as i32, (y * 26.0) as i32);
        assert!(*left >= -x && *right <= 48 - x, "{place:?}: {left} {right}");
        assert!(*top >= -y && *bottom <= 26 - y, "{place:?}: {top} {bottom}");
    }
}

#[test]
fn req_text_005_3_size_and_position_follow_the_scale_of_the_display() {
    let mut screen = require_gpu!(screen());
    let look = TextLook::new(20.0)
        .with_width(60.0)
        .with_outline(2.0, linear(RED))
        .with_shadow(5.0, linear(BLUE));
    for place in [
        ScreenPlace::TopLeft,
        ScreenPlace::Center,
        ScreenPlace::BottomRight,
    ] {
        let offset = match place {
            ScreenPlace::BottomRight => [-20.0, -10.0],
            _ => [20.0, 10.0],
        };
        let text = TextOnScreen::new("HHHH HH").with_look(look.clone());
        let text = text.at(place, offset);
        screen.scale(1.0);
        let once = from_place(screen.ink(text.clone()), place, (WIDTH, HEIGHT));
        screen.scale(2.0);
        let entity = screen.add(text);
        let picture = screen.saved(&format!("scale_2_{place:?}"));
        screen.remove(entity);
        let ink = screen.ink_of(&picture).expect("the text is seen");
        let twice = from_place(ink, place, (WIDTH, HEIGHT));
        for (once, twice) in once.iter().zip(twice) {
            assert!(near(2 * once, twice, 2), "{place:?}: {once} became {twice}");
        }
    }
}

#[test]
fn req_text_005_4_an_outline_has_a_colour_and_a_width() {
    let mut screen = require_gpu!(screen());
    let look = TextLook::new(60.0);
    let plain = screen.ink(centered("WWW", look.clone()));
    let glyphs = screen.solid(centered("WWW", look.clone()), WHITE);
    for width in [2, 4] {
        let outlined = look.clone().with_outline(width as f32, linear(RED));
        let entity = screen.add(centered("WWW", outlined));
        let picture = screen.saved(&format!("outline_{width}"));
        screen.remove(entity);
        let ink = screen.ink_of(&picture).expect("the text is seen");
        let expected = [-width, -width, width, width];
        for ((with, without), by) in ink.edges().iter().zip(plain.edges()).zip(expected) {
            assert!(near(*with, without + by, 1), "{width}: {ink:?}, {plain:?}");
        }
        assert!(!pixels_of(&picture, RED).is_empty());
        // The outline of a glyph does not cover the glyph beside it.
        assert!(are_white(&picture, &glyphs), "{width}");
    }
}

#[test]
fn req_text_005_4_a_shadow_has_a_colour_and_a_width() {
    let mut screen = require_gpu!(screen());
    let look = TextLook::new(60.0);
    let plain = screen.ink(centered("HHH", look.clone()));
    let glyphs = screen.solid(centered("HHH", look.clone()), WHITE);
    for width in [3, 6] {
        let shadowed = look.clone().with_shadow(width as f32, linear(BLUE));
        let entity = screen.add(centered("HHH", shadowed));
        let picture = screen.saved(&format!("shadow_{width}"));
        screen.remove(entity);
        let ink = screen.ink_of(&picture).expect("the text is seen");
        let [left, top, right, bottom] = plain.edges();
        assert_eq!(ink.edges(), [left, top, right + width, bottom + width]);
        assert!(pixels_of(&picture, BLUE).len() > 100);
        assert!(are_white(&picture, &glyphs), "the shadow is behind");
    }
    // Both: the shadow is that of the text with its outline, behind both.
    let both = look.with_outline(2.0, linear(RED));
    let outline = screen.solid(centered("HHH", both.clone()), RED);
    let both = both.with_shadow(8.0, linear(BLUE));
    let entity = screen.add(centered("HHH", both));
    let picture = screen.saved("outline_and_shadow");
    screen.remove(entity);
    assert_eq!(pixels_of(&picture, RED), outline);
    let blue = Ink::around(pixels_of(&picture, BLUE).into_iter()).expect("a shadow");
    assert!(
        near(blue.right, plain.right + 2 + 8, 1),
        "{blue:?} {plain:?}"
    );
}

/// A picture that is exposed twice as bright and goes through a tone curve.
fn bright() -> RenderConfig {
    let mut config = RenderConfig {
        tonemapping: Tonemapping::ACES,
        ..RenderConfig::default()
    };
    config.output.exposure = 1.0;
    config
}

#[test]
fn req_text_005_5_exposure_and_tone_mapping_do_not_change_the_colour() {
    // sRGB of a linear 0.2, 0.5 and 0.05.
    let on_screen = Rgba([124, 188, 63, 255]);
    let look = TextLook::new(80.0).with_color(Vec4::new(0.2, 0.5, 0.05, 1.0));
    let mut plain = require_gpu!(screen());
    let mut bright = Screen::new(&bright()).expect("there is a GPU");
    assert_ne!(plain.empty, bright.empty, "the scene itself is brighter");
    let expected = plain.solid(centered("HHH", look.clone()), on_screen);
    assert!(expected.len() > 1000, "{} pixels", expected.len());
    let entity = bright.add(centered("HHH", look));
    let picture = bright.saved("colour");
    bright.remove(entity);
    assert_eq!(pixels_of(&picture, on_screen), expected);
}

#[test]
fn req_text_005_5_text_has_the_resolution_of_the_display() {
    let mut config = RenderConfig::default();
    let mut full = require_gpu!(Screen::new(&config));
    config.output.scale = 0.5;
    let mut half = Screen::new(&config).expect("there is a GPU");
    let text = centered("Sharp text", TextLook::new(30.0));
    let expected = full.solid(text.clone(), WHITE);
    let entity = half.add(text.clone());
    let picture = half.saved("render_scale_half");
    half.remove(entity);
    assert!(expected.len() > 300, "{} pixels", expected.len());
    assert_eq!(pixels_of(&picture, WHITE), expected);
    assert_eq!(full.ink(text.clone()), half.ink(text));
}

#[test]
fn req_text_005_6_text_is_changed_hidden_and_removed_between_frames() {
    let mut screen = require_gpu!(screen());
    let entity = screen.add(centered("HHH", TextLook::new(20.0)));
    let first = screen.seen().expect("the text is seen");

    screen.change(entity, |text| text.text = "HHHHHH".to_string());
    let longer = screen.seen().expect("the text is seen");
    assert!(longer.width() > first.width(), "{first:?} {longer:?}");

    screen.change(entity, |text| text.look.color = linear(RED).to_array());
    assert!(!pixels_of(&screen.picture(), RED).is_empty());

    screen.change(entity, |text| text.offset = [0.0, 50.0]);
    let moved = screen.seen().expect("the text is seen");
    assert_eq!(moved.top, longer.top + 50);

    screen.change(entity, |text| text.visible = false);
    assert_eq!(screen.picture(), screen.empty, "hidden");
    screen.change(entity, |text| text.visible = true);
    assert_eq!(screen.seen(), Some(moved), "shown again");

    let world = screen.renderer.world_mut();
    assert!(world.remove::<TextOnScreen>(entity));
    assert_eq!(screen.picture(), screen.empty, "removed");
}

#[test]
fn req_text_005_7_the_text_with_the_higher_order_is_in_front() {
    let mut screen = require_gpu!(screen());
    let text = |color, order| {
        let look = TextLook::new(80.0).with_color(linear(color));
        centered("H", look).with_order(order)
    };
    let red = screen.add(text(RED, 1));
    let green = screen.add(text(GREEN, 0));
    let picture = screen.saved("order");
    assert!(pixels_of(&picture, RED).len() > 300);
    assert!(pixels_of(&picture, GREEN).is_empty());

    screen.change(green, |text| text.order = 2);
    let picture = screen.picture();
    assert!(pixels_of(&picture, GREEN).len() > 300);
    assert!(pixels_of(&picture, RED).is_empty());

    // A shadow belongs to its text: it covers the texts behind that text.
    screen.change(green, |text| {
        text.look = text.look.clone().with_shadow(6.0, linear(BLUE));
    });
    screen.change(red, |text| text.offset = [6.0, 6.0]);
    assert!(pixels_of(&screen.picture(), RED).is_empty());
}

// REQ-RND-035, criteria 1 and 2
#[test]
fn req_text_005_text_that_does_not_change_makes_nothing_new() {
    let mut screen = require_gpu!(screen());
    let counts = |screen: &mut Screen| {
        screen.renderer.run(1).expect("frame should render");
        screen.renderer.frame_counts()
    };
    counts(&mut screen);
    let without = counts(&mut screen);
    let look = TextLook::new(20.0).with_font(OTHER_FONT);
    let entity = screen.add(centered("Score 100", look));
    let first = counts(&mut screen);
    assert!(first.uploaded_bytes > without.uploaded_bytes, "{first:?}");
    let second = counts(&mut screen);
    let mut expected = without;
    expected.draw_calls = second.draw_calls;
    expected.triangles = second.triangles;
    assert_eq!(second.draw_calls, without.draw_calls + 1);
    assert_eq!(second, expected, "only the draw is new");

    screen.change(entity, |text| text.visible = false);
    assert_eq!(counts(&mut screen), without, "a hidden text costs nothing");
}
