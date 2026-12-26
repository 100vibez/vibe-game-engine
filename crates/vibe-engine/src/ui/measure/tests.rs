//! The rows of a menu follow its texts, up to a share of the screen (REQ-UI-002, criteria 1,
//! 4 and 6). No GPU: the texts are measured as the system that finds the cursor measures them.

use vibe_assets::{vmeta_path_for, AssetGuid, AssetRoot, AssetTypeId, Handle, IdentityName, VMeta};
use vibe_core::App;
use vibe_input::InputPlugin;
use vibe_renderer::FixedView;
use vibe_text::{Fonts, TextStyle};

use super::*;
use crate::ui::{MenuArea, MenuLook, MenuUnits, UiPlugin};

const SCREEN: ScreenArea = ScreenArea {
    size: [800, 600],
    scale: 1.0,
};

/// The hint of a game, wider than a button.
const HINT: &str = "Esc, middle button or scroll down: pause";

/// A message that is wider than the screen.
const MESSAGE: &str = "Cannot load the Archive: the file of the scene is not in the folder \
                       of the game that was started";

/// Buttons of 200 x 40, labels of size 20 (26 high), a gap of 10 and a padding of 20.
fn look() -> MenuLook {
    let mut look = MenuLook::default();
    look.button = [200.0, 40.0];
    look.label_size = 20.0;
    look.gap = 10.0;
    look.padding = 20.0;
    look
}

fn with_label(look: &MenuLook, text: &str) -> Menu {
    Menu::new()
        .with_look(look.clone())
        .label(text)
        .button("ok", "OK")
}

/// The width of a text in the built-in font, measured apart from the menus.
fn width_of(text: &str, size: f32) -> f32 {
    let text = Text::new(text, TextStyle::new(size));
    Fonts::new().layout(&text).size().0.ceil()
}

#[test]
fn req_ui_002_a_row_is_as_wide_as_the_widest_text() {
    let mut texts = MenuTexts::new();
    let layout = MenuLayout::of(&with_label(&look(), HINT), SCREEN, &mut texts);
    let width = width_of(HINT, 20.0);
    assert!(width > 200.0 && width < 640.0, "{width}");
    for item in &layout.items {
        assert_eq!((item.x, item.width), (layout.panel.x + 20.0, width));
    }
    assert_eq!(layout.panel.width, width + 40.0);
    assert_eq!(layout.panel.x, ((800.0 - layout.panel.width) / 2.0).round());
    let heights: Vec<f32> = layout.items.iter().map(|item| item.height).collect();
    assert_eq!(heights, [26.0, 40.0], "one line each, as before");

    // The text of a button counts as that of a label does, at the size of the text.
    let menu = Menu::new()
        .with_look(look())
        .label("Paused")
        .button("ok", HINT);
    let layout = MenuLayout::of(&menu, SCREEN, &mut texts);
    assert_eq!(layout.items[1].width, width_of(HINT, 24.0));
    assert_eq!(layout.items[0].width, layout.items[1].width);

    // Texts that fit leave the rows as wide as a button.
    let layout = MenuLayout::of(&with_label(&look(), "Paused"), SCREEN, &mut texts);
    assert_eq!((layout.items[0].width, layout.panel.width), (200.0, 240.0));
}

#[test]
fn req_ui_002_a_text_wider_than_its_share_of_the_screen_is_broken_into_lines() {
    let mut texts = MenuTexts::new();
    assert!(width_of(MESSAGE, 20.0) > 800.0, "wider than the screen");
    let word = "x".repeat(120);
    for text in [MESSAGE, word.as_str()] {
        let laid_out = texts.lay_out(&with_label(&look(), text), SCREEN);
        let (label, button) = (laid_out.layout.items[0], laid_out.layout.items[1]);
        assert_eq!(label.width, 640.0, "80% of the screen");
        let lines = laid_out.texts[0].as_ref().expect("a text").lines().to_vec();
        assert!(lines.len() >= 2, "{lines:?}");
        assert!(lines.iter().all(|line| line.width <= 640.0), "{lines:?}");
        assert_eq!(label.height, lines.len() as f32 * 26.0);
        assert_eq!(button.y, label.y + label.height + 10.0, "under all lines");
        let panel = laid_out.layout.panel;
        assert!(
            panel.x >= 0.0 && panel.x + panel.width <= 800.0,
            "{panel:?}"
        );
        assert!(
            panel.y >= 0.0 && panel.y + panel.height <= 600.0,
            "{panel:?}"
        );
    }
}

#[test]
fn req_ui_002_the_look_gives_the_share_of_the_screen() {
    let mut texts = MenuTexts::new();
    let mut row = |share: f32| {
        let mut look = look();
        look.widest_row = share;
        let laid_out = texts.lay_out(&with_label(&look, MESSAGE), SCREEN);
        let lines = laid_out.texts[0].as_ref().expect("a text").lines().to_vec();
        let width = laid_out.layout.items[0].width;
        assert!(lines.iter().all(|line| line.width <= width), "{share}");
        width
    };
    assert_eq!(row(0.5), 400.0);
    assert_eq!(row(1.0), 800.0);
    // A button of the look that is wider than the share keeps its width.
    assert_eq!(row(0.1), 200.0);
    assert_eq!(row(0.0), 200.0);
    // A share that is no share is the whole screen.
    assert_eq!(row(3.0), 800.0);
    assert_eq!(row(-1.0), 200.0);
    assert_eq!(row(f32::NAN), 800.0);
}

#[test]
fn req_ui_002_a_button_is_as_high_as_the_lines_of_its_text() {
    let mut texts = MenuTexts::new();
    let menu = |look: MenuLook| Menu::new().with_look(look).button("ok", MESSAGE);
    let laid_out = texts.lay_out(&menu(look()), SCREEN);
    let lines = laid_out.texts[0].as_ref().expect("a text").lines().len();
    assert!(lines >= 2);
    // Lines of a text of size 24 are 31.2 high.
    let height = (lines as f32 * 24.0 * 1.3).round();
    assert!(height > 40.0);
    assert_eq!(laid_out.layout.items[0].height, height);

    let mut high = look();
    high.button = [200.0, 300.0];
    let layout = MenuLayout::of(&menu(high), SCREEN, &mut texts);
    assert_eq!(
        layout.items[0].height, 300.0,
        "as the look says, when that is more"
    );
}

#[test]
fn req_ui_002_rows_follow_the_text_at_the_scale_of_the_display() {
    let mut texts = MenuTexts::new();
    let at = |scale, texts: &mut MenuTexts| {
        let screen = ScreenArea {
            size: [1600, 1200],
            scale,
        };
        MenuLayout::of(&with_label(&look(), HINT), screen, texts)
    };
    let (one, two) = (at(1.0, &mut texts), at(2.0, &mut texts));
    assert_eq!(two.items[0].width, width_of(HINT, 40.0));
    assert!((two.items[0].width - 2.0 * one.items[0].width).abs() <= 1.0);
    assert_eq!(two.items[0].height, 2.0 * one.items[0].height);
}

/// A menu in the pixels of a fixed view: the share is of the width of the view, whatever the
/// window is.
#[test]
fn req_ui_002_the_share_is_of_the_view_for_a_menu_in_view_pixels() {
    let mut look = look();
    look.text = TextLook::new(6.0);
    look.label_size = 8.0;
    look.button = [60.0, 10.0];
    let menu = with_label(&look, HINT).with_units(MenuUnits::ViewPixels);
    let text = width_of(HINT, 8.0);
    assert!(text > 128.0 && text < 256.0, "{text}");
    for window in [[1280, 720], [1920, 1080]] {
        let window = ScreenArea {
            size: window,
            scale: 1.0,
        };
        let area = MenuArea::of(menu.units, window, Some(FixedView::new(160, 90)));
        let layout = MenuLayout::of(&menu, area.screen, &mut MenuTexts::new());
        // 80 % of the 160 pixels of the view, and two lines of 8 x 1.3.
        for item in &layout.items {
            assert_eq!(item.width, 128.0, "{window:?}");
        }
        assert_eq!(layout.items[0].height, 21.0, "{window:?}");
        // In the window that is the same share of the picture of the view.
        let shown = area.to_window(layout.items[0]);
        assert_eq!(shown.width, 0.8 * window.size[0] as f32, "{window:?}");
    }
}

/// A font of a game that is not the built-in one.
fn other_font() -> FontFile {
    let bytes = include_bytes!("../../../../vibe-text/tests/fonts/Inter-Bold.ttf");
    FontFile::new(bytes.to_vec()).expect("a font")
}

fn width_in(file: &FontFile, text: &str, size: f32) -> f32 {
    let mut fonts = Fonts::new();
    fonts.add_as("other", file);
    let text = Text::new(text, TextStyle::new(size).with_family("other"));
    fonts.layout(&text).size().0.ceil()
}

/// An app with the menu of one label in a font of the game that is not loaded.
fn app_with_a_font() -> (App, Handle<FontFile>, Menu) {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.add_plugin(UiPlugin);
    app.insert_resource(Assets::<FontFile>::default());
    let mut names = AssetNames::default();
    let font: Handle<FontFile> = names.handle("label.ttf");
    app.insert_resource(names);
    let mut look = look();
    look.text = look.text.with_font("label.ttf");
    let menu = with_label(&look, HINT);
    app.world_mut().spawn(menu.clone());
    (app, font, menu)
}

/// The width of the label after a frame.
fn width_after_a_frame(app: &mut App, menu: &Menu) -> f32 {
    app.update();
    let mut texts = app.world_mut().resource_mut::<MenuTexts>();
    MenuLayout::of(menu, SCREEN, &mut texts).items[0].width
}

// A game fills a store at its start and puts it in the place of the first later, after the
// menu has seen a newer change of that (REQ-ASSET-030, criterion 7).
#[test]
fn req_asset_030_a_menu_follows_a_store_of_fonts_that_was_filled_before() {
    let (mut app, font, menu) = app_with_a_font();
    let mut prepared = Assets::<FontFile>::default();
    prepared.insert_with_id(font.id(), other_font());
    let bytes = include_bytes!("../../../../vibe-text/tests/fonts/Inter-Italic.ttf");
    let file = FontFile::new(bytes.to_vec()).expect("a font");
    let first = width_in(&file, HINT, 20.0);
    let mut fonts = app.world_mut().resource_mut::<Assets<FontFile>>();
    fonts.insert_with_id(font.id(), file);
    assert_eq!(width_after_a_frame(&mut app, &menu), first);

    app.insert_resource(prepared);

    let second = width_in(&other_font(), HINT, 20.0);
    assert!((first - second).abs() > 5.0, "{first} {second}");
    assert_eq!(width_after_a_frame(&mut app, &menu), second);
}

#[test]
fn req_ui_002_a_menu_is_measured_in_its_font_when_that_is_loaded() {
    let (mut app, font, menu) = app_with_a_font();
    let width = |app: &mut App| width_after_a_frame(app, &menu);
    let built_in = width_of(HINT, 20.0);
    assert_eq!(width(&mut app), built_in, "until the font is there");

    let file = other_font();
    let own = width_in(&file, HINT, 20.0);
    assert!(own > 200.0 && (own - built_in).abs() > 20.0, "{own}");
    let mut fonts = app.world_mut().resource_mut::<Assets<FontFile>>();
    fonts.insert_with_id(font.id(), file);
    assert_eq!(width(&mut app), own);

    // The game puts another font under the same handle: the menu follows it, as the
    // renderer does (REQ-ASSET-030).
    let bytes = include_bytes!("../../../../vibe-text/tests/fonts/Inter-Italic.ttf");
    let file = FontFile::new(bytes.to_vec()).expect("a font");
    let replaced = width_in(&file, HINT, 20.0);
    assert!((replaced - own).abs() > 5.0, "{replaced} {own}");
    let mut fonts = app.world_mut().resource_mut::<Assets<FontFile>>();
    fonts.insert_with_id(font.id(), file);
    assert_eq!(width(&mut app), replaced);

    // The font leaves its store: the menu is measured in the built-in font again.
    let mut fonts = app.world_mut().resource_mut::<Assets<FontFile>>();
    assert!(fonts.remove(&font).is_some());
    assert_eq!(width(&mut app), built_in);

    // It comes back, also in a store that takes the place of the first.
    let mut fonts = Assets::<FontFile>::default();
    fonts.insert_with_id(font.id(), other_font());
    app.insert_resource(fonts);
    assert_eq!(width(&mut app), own);
}

/// Characters that the built-in font lacks and that both faces of Inter below have, in
/// different widths: enough of them for a row that is wider than a button.
const OTHER_CHARACTERS: &str = "\u{203b}\u{203b}\u{203b}\u{203b}\u{203b}\u{203b}\u{203b}\u{203b}\
                                \u{203b}\u{203b}\u{203b}\u{203b}\u{203b}\u{203b}\u{203b}\u{203b}";
const BOLD: &[u8] = include_bytes!("../../../../vibe-text/tests/fonts/Inter-Bold.ttf");
const ITALIC: &[u8] = include_bytes!("../../../../vibe-text/tests/fonts/Inter-Italic.ttf");

/// The width of the characters in the built-in font when only this font has them.
fn width_from(bytes: &[u8]) -> f32 {
    let mut fonts = Fonts::new();
    fonts.add_as("other", &FontFile::new(bytes.to_vec()).expect("a font"));
    let text = Text::new(OTHER_CHARACTERS, TextStyle::new(20.0));
    fonts.layout(&text).size().0.ceil()
}

/// An app with a menu in the built-in font whose label has the other characters, and
/// without a font of the game.
fn app_with_other_characters() -> (App, Menu) {
    let mut app = App::new();
    app.add_plugin(InputPlugin);
    app.add_plugin(UiPlugin);
    app.insert_resource(Assets::<FontFile>::default());
    app.insert_resource(AssetNames::default());
    let menu = with_label(&look(), OTHER_CHARACTERS);
    app.world_mut().spawn(menu.clone());
    (app, menu)
}

/// Puts a font into the store as the loading does, under the handle of a path.
fn load_font(app: &mut App, path: &str, bytes: &[u8]) {
    let mut names = app.world_mut().resource_mut::<AssetNames>();
    let font: Handle<FontFile> = names.handle(path);
    let file = FontFile::new(bytes.to_vec()).expect("a font");
    let mut fonts = app.world_mut().resource_mut::<Assets<FontFile>>();
    fonts.insert_with_id(font.id(), file);
}

// Criterion 8: the renderer draws such a character in a font that no menu names, so the
// rows are measured in it too.
#[test]
fn req_ui_002_a_character_of_another_font_is_measured_in_that_font() {
    let (mut app, menu) = app_with_other_characters();
    let width = |app: &mut App| width_after_a_frame(app, &menu);
    assert_eq!(width(&mut app), 200.0, "boxes, narrower than a button");

    let bold = width_from(BOLD);
    assert!(bold > 220.0 && bold < 640.0, "{bold}");
    load_font(&mut app, "fonts/of-a-text.ttf", BOLD);
    assert_eq!(width(&mut app), bold);
}

// Criterion 8: of two fonts that have the character, the one whose path comes first gives
// it, whichever was named or loaded first.
#[test]
fn req_ui_002_the_font_with_the_first_path_gives_a_character() {
    let (bold, italic) = (width_from(BOLD), width_from(ITALIC));
    assert!((bold - italic).abs() > 5.0, "{bold} {italic}");
    let fonts = [("fonts/b.ttf", BOLD, bold), ("fonts/a.ttf", ITALIC, italic)];
    for order in [[0, 1], [1, 0]] {
        let (mut app, menu) = app_with_other_characters();
        for (path, bytes, _) in order.map(|at| fonts[at]) {
            load_font(&mut app, path, bytes);
        }
        assert_eq!(width_after_a_frame(&mut app, &menu), italic, "{order:?}");
    }

    // A font that arrives later and has its place before the one that is there.
    let (mut app, menu) = app_with_other_characters();
    load_font(&mut app, "fonts/b.ttf", BOLD);
    assert_eq!(width_after_a_frame(&mut app, &menu), bold);
    load_font(&mut app, "fonts/a.ttf", ITALIC);
    assert_eq!(width_after_a_frame(&mut app, &menu), italic);
    // And one that has its place after it changes nothing.
    load_font(&mut app, "fonts/c.ttf", BOLD);
    assert_eq!(width_after_a_frame(&mut app, &menu), italic);
}

// Criterion 8: a font that is named by its identity has the place of its file's path.
#[test]
fn req_ui_002_a_font_named_by_its_identity_has_the_place_of_its_path() {
    let folder = std::env::temp_dir().join(format!("vibe-fonts-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(folder.join("fonts")).expect("a folder");
    std::fs::write(folder.join("fonts/z.ttf"), ITALIC).expect("written");
    let guid = AssetGuid::from_bytes([9; 16]);
    let metadata = VMeta::new(guid, AssetTypeId::Font);
    let beside = vmeta_path_for(folder.join("fonts/z.ttf"));
    metadata.save(beside).expect("written");
    let root = AssetRoot::new(&folder);

    // As a text, the name is before the path of the other font; the path of its file is after.
    let name = IdentityName::new(guid).to_string();
    assert!(name.as_str() < "fonts/b.ttf", "{name}");
    let (mut app, menu) = app_with_other_characters();
    let mut names = app.world_mut().resource_mut::<AssetNames>();
    names.use_identities_of(&root);
    load_font(&mut app, "fonts/b.ttf", BOLD);
    load_font(&mut app, &name, ITALIC);
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(width_after_a_frame(&mut app, &menu), width_from(BOLD));
}
