//! What the tests of the pictures (`tests/render_features/text_on_screen.rs`) cannot see of the
//! texts of a scene. Without a GPU the tests that draw are skipped, unless
//! `VIBE_REQUIRE_GPU` is set.

use std::sync::Arc;

use vibe_assets::{Assets, Handle};
use vibe_core::ecs::World;
use vibe_renderer::{RenderContext, ScreenPlace, TextLook};
use vibe_text::{FontFile, Fonts, BUILTIN_FONT};

use super::*;
use crate::render::capture::read_texture;
use crate::render::extraction::collect_texts;
use crate::render::test_gpu::headless;
use crate::render::DisplayScale;
use crate::ui::{BoxLook, Menu, MenuItem, MenuLayout, MenuLook, MenuState, MenuTexts};

const SIZE: u32 = 128;
/// A font that is not the built-in one, from the tests of the text crate.
const OTHER_FONT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../vibe-text/tests/fonts/Inter-Bold.ttf"
);

/// What draws the texts of a world on targets of one format.
struct Target {
    context: RenderContext,
    format: wgpu::TextureFormat,
    text: FrameText,
    world: World,
}

impl Target {
    fn new(format: wgpu::TextureFormat) -> Option<Self> {
        let context = headless(SIZE, SIZE)?;
        let text = FrameText::new(&context.device, format);
        let mut world = World::new();
        world.insert_resource(Assets::<FontFile>::default());
        Some(Self {
            context,
            format,
            text,
            world,
        })
    }

    /// Draws the texts of the world over black, which is what a new texture has.
    fn draw(&mut self) -> image::RgbaImage {
        let (device, queue) = (&self.context.device, &self.context.queue);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Screen Text Test Target"),
            size: wgpu::Extent3d {
                width: SIZE,
                height: SIZE,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let texts = collect_texts(&mut self.world);
        let stores = Stores::of(&self.world);
        let target = (&view, [SIZE, SIZE], None);
        self.text
            .draw_scene((device, queue), target, &texts, stores);
        read_texture(device, queue, &texture).expect("read back")
    }

    fn layouts(&self) -> u64 {
        self.text.scene_layouts.layouts()
    }
}

fn target() -> Option<Target> {
    Target::new(wgpu::TextureFormat::Bgra8UnormSrgb)
}

fn is_seen(picture: &image::RgbaImage) -> bool {
    picture.pixels().any(|pixel| pixel.0[..3] != [0, 0, 0])
}

#[test]
fn req_text_004_a_text_of_a_scene_is_laid_out_only_when_it_changes() {
    let Some(mut target) = target() else { return };
    let first = target.world.spawn(TextOnScreen::new("one"));
    target.world.spawn(TextOnScreen::new("two"));
    target.draw();
    target.draw();
    assert_eq!(target.layouts(), 2);

    let mut text = target.world.get_mut::<TextOnScreen>(first).expect("a text");
    text.offset = [10.0, 10.0];
    text.look.color = [1.0, 0.0, 0.0, 1.0];
    target.draw();
    assert_eq!(
        target.layouts(),
        2,
        "the place and the colour are no layout"
    );

    let mut text = target.world.get_mut::<TextOnScreen>(first).expect("a text");
    text.text = "three".to_string();
    target.draw();
    assert_eq!(target.layouts(), 3);
}

#[test]
fn req_scene_045_the_texts_of_a_scene_that_is_not_shown_yet_are_not_drawn() {
    let mut world = World::new();
    let request = crate::Scenes::default().load(crate::SceneSource::Embedded("{}"));
    let menu = || Menu::new().button("quit", "Quit");
    world.spawn(menu());
    world.spawn(TextOnScreen::new("Loading"));
    let staged = [world.spawn(menu()), world.spawn(TextOnScreen::new("Two"))];
    for entity in staged {
        world.insert(entity, crate::Staged(request));
    }
    let texts = collect_texts(&mut world);
    assert_eq!((texts.texts.len(), texts.menus.len()), (1, 1));
    for entity in staged {
        world.remove::<crate::Staged>(entity);
    }
    let texts = collect_texts(&mut world);
    assert_eq!((texts.texts.len(), texts.menus.len()), (2, 2));
}

#[test]
fn req_text_005_a_text_waits_for_its_font() {
    let Some(mut target) = target() else { return };
    let look = TextLook::default().with_font("label.ttf");
    target
        .world
        .spawn(TextOnScreen::new("text").with_look(look));
    assert!(!is_seen(&target.draw()), "the font is not loaded");

    let font = collect_texts(&mut target.world).fonts().next();
    let font = font.expect("the text names a font");
    let file = FontFile::new(BUILTIN_FONT.to_vec()).expect("a font");
    let mut fonts = target.world.resource_mut::<Assets<FontFile>>();
    fonts.insert_with_id(font, file);
    assert!(is_seen(&target.draw()));
    assert_eq!(target.text.fonts.lock().ids().len(), 1);

    // The font is removed, as it is some time after its last use.
    let failed = vibe_assets::LoadState::Failed("gone".to_string());
    let mut fonts = target.world.resource_mut::<Assets<FontFile>>();
    fonts.set_load_state(&Handle::new(font), failed);
    assert!(is_seen(&target.draw()), "in the built-in font");
}

// A game that takes a font out of its store itself: the glyphs made from it are dropped
// before the next picture, the text waits, and it is drawn again from the data that the
// store holds then.
#[test]
fn req_asset_030_a_text_does_not_keep_a_font_that_left_its_store() {
    let Some(mut target) = target() else { return };
    let look = TextLook::default().with_font("label.ttf");
    target
        .world
        .spawn(TextOnScreen::new("text").with_look(look));
    let font = collect_texts(&mut target.world).fonts().next();
    let font = font.expect("the text names a font");
    let file = || FontFile::new(BUILTIN_FONT.to_vec()).expect("a font");
    let mut fonts = target.world.resource_mut::<Assets<FontFile>>();
    fonts.insert_with_id(font, file());
    assert!(is_seen(&target.draw()));
    assert_eq!(target.text.fonts.lock().ids().len(), 1);

    let mut fonts = target.world.resource_mut::<Assets<FontFile>>();
    assert!(fonts.remove(&Handle::new(font)).is_some());
    assert!(!is_seen(&target.draw()), "the store has no such font");
    assert!(
        target.text.fonts.lock().ids().is_empty(),
        "its glyphs are dropped"
    );

    let mut fonts = target.world.resource_mut::<Assets<FontFile>>();
    fonts.insert_with_id(font, file());
    assert!(is_seen(&target.draw()), "with the font that is there now");
    assert_eq!(target.text.fonts.lock().ids().len(), 1);

    // Another font under the handle, without a removal before it: the letters change.
    let builtin = target.draw();
    let other = std::fs::read(OTHER_FONT).expect("the other font");
    let mut fonts = target.world.resource_mut::<Assets<FontFile>>();
    fonts.insert_with_id(font, FontFile::new(other).expect("a font"));
    let changed = target.draw();
    assert!(is_seen(&changed));
    assert!(
        changed != builtin,
        "the glyphs of the font before are not kept"
    );
}

#[test]
fn req_text_005_3_a_world_without_a_scale_has_a_scale_of_one() {
    let mut world = World::new();
    assert_eq!(collect_texts(&mut world).scale, 1.0);
    DisplayScale(2.0).put_into(&mut world);
    assert_eq!(collect_texts(&mut world).scale, 2.0);
}

#[test]
fn req_text_005_5_the_colour_is_the_same_on_a_target_that_does_not_encode() {
    let look = TextLook::new(100.0).with_color([0.2, 0.5, 0.05, 1.0]);
    let text = TextOnScreen::new("H")
        .with_look(look.with_outline(4.0, [0.0, 0.2, 0.0, 1.0]))
        .at(ScreenPlace::Center, [0.0; 2]);
    let draw = |format| {
        let mut target = Target::new(format)?;
        target.world.spawn(text.clone());
        Some(target.draw())
    };
    let Some(encoded) = draw(wgpu::TextureFormat::Bgra8UnormSrgb) else {
        return;
    };
    let plain = draw(wgpu::TextureFormat::Bgra8Unorm).expect("there is a GPU");
    for color in [[124_u8, 188, 63, 255], [0, 124, 0, 255]] {
        // GPUs round differently, so a channel can be off by one.
        let same = |pixel: &&image::Rgba<u8>| {
            let mut channels = pixel.0.iter().zip(color);
            channels.all(|(a, b)| a.abs_diff(b) <= 1)
        };
        let count = |picture: &image::RgbaImage| picture.pixels().filter(same).count();
        let (encoded, plain) = (count(&encoded), count(&plain));
        assert!(encoded > 100, "{color:?}: {encoded}");
        assert!(encoded.abs_diff(plain) < encoded / 20, "{encoded} {plain}");
    }
}

#[test]
fn req_text_005_a_size_that_cannot_be_drawn_is_left_out() {
    let mut fonts = Fonts::new();
    for size in [0.0, -5.0, f32::NAN, f32::INFINITY] {
        let text = TextOnScreen::new("text").with_look(TextLook::new(size));
        assert!(
            describe(&text.text, &text.look, None, 1.0).is_none(),
            "{size}"
        );
    }
    let huge = TextOnScreen::new("text").with_look(TextLook::new(1e9).with_width(-1.0));
    let huge = describe(&huge.text, &huge.look, None, 1.0).expect("a size that is made smaller");
    assert!(fonts.layout(&huge).size().1.is_finite());
}

#[test]
fn texts_are_the_same_when_their_components_are() {
    let text = |order| ExtractedText {
        text: Arc::new(TextOnScreen::new("a").with_order(order)),
        font: None,
    };
    assert_eq!(text(1), text(1));
    assert_ne!(text(1), text(2));
}

/// How often the boxes of menus were sent to the GPU, if a menu was ever drawn.
fn box_uploads(target: &Target) -> Option<u64> {
    let boxes = target.text.boxes.as_ref()?;
    Some(boxes.counters().uploads)
}

fn pause_menu() -> Menu {
    Menu::new()
        .label("Paused")
        .button("resume", "Resume")
        .button("quit", "Quit")
}

#[test]
fn req_ui_005_a_menu_that_did_not_change_is_not_laid_out_or_sent_again() {
    let Some(mut target) = target() else { return };
    let menu = target.world.spawn(pause_menu());
    assert!(is_seen(&target.draw()));
    target.draw();
    target.draw();
    assert_eq!(target.layouts(), 3, "one for each item");
    assert_eq!(box_uploads(&target), Some(1));

    // The focus moves: the boxes are sent again, and no text is laid out or drawn.
    let glyphs = target.text.screen.counters().glyphs_rasterized;
    let mut state = MenuState::default();
    state.focus(2);
    target.world.insert(menu, state);
    target.draw();
    target.draw();
    assert_eq!(target.layouts(), 3);
    assert_eq!(box_uploads(&target), Some(2));
    assert_eq!(target.text.screen.counters().glyphs_rasterized, glyphs);

    // A new label: only that text is laid out.
    let mut menu = target.world.get_mut::<Menu>(menu).expect("a menu");
    menu.items[0] = MenuItem::Label {
        text: "Paused!".to_string(),
    };
    target.draw();
    assert_eq!(target.layouts(), 4);
}

#[test]
fn req_ui_007_a_prompt_written_in_each_frame_with_the_same_text_costs_nothing() {
    let Some(mut target) = target() else { return };
    let prompt = target.world.spawn(Menu::new().label("E: pick up"));
    let score = target.world.spawn(TextOnScreen::new("Score 10"));
    target.draw();
    let glyphs = target.text.screen.counters().glyphs_rasterized;
    for _ in 0..3 {
        // What a system of the game does in each frame: it writes the text, which marks the
        // components as changed.
        let mut menu = target.world.get_mut::<Menu>(prompt).expect("a prompt");
        menu.items[0] = MenuItem::Label {
            text: "E: pick up".to_string(),
        };
        let mut text = target.world.get_mut::<TextOnScreen>(score).expect("a text");
        text.text = "Score 10".to_string();
        target.draw();
    }
    assert_eq!(target.layouts(), 2);
    assert_eq!(box_uploads(&target), Some(1));
    assert_eq!(target.text.screen.counters().glyphs_rasterized, glyphs);

    let mut text = target.world.get_mut::<TextOnScreen>(score).expect("a text");
    text.text = "Score 11".to_string();
    target.draw();
    assert_eq!(target.layouts(), 3, "only the text that changed");
}

#[test]
fn req_ui_005_a_frame_without_a_menu_makes_nothing_for_boxes() {
    let Some(mut target) = target() else { return };
    target.world.spawn(TextOnScreen::new("Score"));
    target.world.spawn(pause_menu().with_visible(false));
    target.draw();
    assert_eq!(box_uploads(&target), None);
}

#[test]
fn req_ui_006_a_menu_waits_for_its_font() {
    let Some(mut target) = target() else { return };
    let mut menu = pause_menu();
    menu.look.text = menu.look.text.with_font("menu.ttf");
    target.world.spawn(menu);
    assert!(!is_seen(&target.draw()), "the font is not loaded");

    let font = collect_texts(&mut target.world).fonts().next();
    let font = font.expect("the menu names a font");
    let file = FontFile::new(BUILTIN_FONT.to_vec()).expect("a font");
    let mut fonts = target.world.resource_mut::<Assets<FontFile>>();
    fonts.insert_with_id(font, file);
    assert!(is_seen(&target.draw()));
}

#[test]
fn req_ui_005_the_focused_and_the_pressed_button_have_their_looks() {
    let Some(mut target) = target() else { return };
    let mut menu = pause_menu().without_panel();
    menu.look.button = [100.0, 20.0];
    menu.look.normal = BoxLook::new([0.0, 1.0, 0.0, 1.0]);
    menu.look.focused = BoxLook::new([0.0, 0.0, 1.0, 1.0]);
    menu.look.pressed = BoxLook::new([1.0, 0.0, 0.0, 1.0]);
    let colours = |picture: &image::RgbaImage| {
        let has = |rgb: [u8; 3]| picture.pixels().any(|pixel| pixel.0[..3] == rgb);
        [has([0, 255, 0]), has([0, 0, 255]), has([255, 0, 0])]
    };
    let entity = target.world.spawn(menu);
    assert_eq!(
        colours(&target.draw()),
        [true, false, false],
        "no state yet"
    );

    let focused = MenuState {
        focused: Some(1),
        ..MenuState::default()
    };
    target.world.insert(entity, focused);
    assert_eq!(colours(&target.draw()), [true, true, false]);

    let pressed = MenuState {
        pressed: Some(1),
        ..focused
    };
    target.world.insert(entity, pressed);
    assert_eq!(colours(&target.draw()), [true, false, true]);
}

/// The columns of the picture that a text reaches, from the first to the last.
fn reach(picture: &image::RgbaImage) -> (f32, f32) {
    let lit = picture.enumerate_pixels();
    let lit = lit.filter(|(.., pixel)| pixel.0[..3] != [0, 0, 0]);
    let columns: Vec<f32> = lit.map(|(x, ..)| x as f32).collect();
    let first = columns.iter().copied().fold(f32::INFINITY, f32::min);
    let last = columns.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    (first, last)
}

/// Whether a text that reaches these columns fills the row and stays in it.
fn inside(row: crate::ui::Rect, (first, last): (f32, f32)) -> bool {
    first >= row.x - 1.0 && last <= row.x + row.width + 1.0 && last - first > row.width - 8.0
}

// REQ-UI-002, criterion 8: a world has one set of fonts. A font that arrives, and that no
// text names, changes the rows of a shown menu and its picture in the same frame.
#[test]
fn req_ui_002_a_font_that_arrives_changes_the_rows_and_the_picture_in_one_frame() {
    let Some(mut target) = target() else { return };
    target.world.insert_resource(MenuTexts::new());
    let mut look = MenuLook::default();
    look.text = TextLook::new(16.0).with_color([1.0; 4]);
    look.label_size = 16.0;
    look.button = [20.0, 20.0];
    look.widest_row = 1.0;
    // Four characters that the built-in font lacks and the other font has.
    let menu = Menu::new().with_look(look).without_panel();
    let menu = menu.label("\u{203b}\u{203b}\u{203b}\u{203b}");
    target.world.spawn(menu.clone());
    let area = ScreenArea {
        size: [SIZE, SIZE],
        scale: 1.0,
    };
    let row = |target: &mut Target| {
        let mut texts = target.world.resource_mut::<MenuTexts>();
        MenuLayout::of(&menu, area, &mut texts).items[0]
    };

    let (picture, boxes) = (target.draw(), row(&mut target));
    assert!(
        inside(boxes, reach(&picture)),
        "{boxes:?} {:?}",
        reach(&picture)
    );

    let other = std::fs::read(OTHER_FONT).expect("the other font");
    let mut fonts = target.world.resource_mut::<Assets<FontFile>>();
    fonts.add(FontFile::new(other).expect("a font"));
    let (picture, letters) = (target.draw(), row(&mut target));
    assert!(
        (letters.width - boxes.width).abs() > 5.0,
        "{boxes:?} {letters:?}"
    );
    assert!(
        inside(letters, reach(&picture)),
        "{letters:?} {:?}",
        reach(&picture)
    );
    let of_menus = target.world.resource::<MenuTexts>().fonts();
    assert!(target.text.fonts.is(of_menus), "one set of fonts");
}
