//! Tests of the theme's own widgets: the drop-down (REQ-EDITOR-210), the check box
//! (REQ-EDITOR-211), the buttons of dialogs (REQ-EDITOR-212) and the text fields
//! (REQ-EDITOR-254), and the check that no pane uses egui's own combo box or check box
//! (ADR-0080).

use egui_kittest::kittest::{NodeT, Queryable};
use egui_kittest::Harness;
use vibe_editor::shell::install_theme;
use vibe_editor::shell::theme;
use vibe_editor::shell::theme::tokens::*;

use crate::theme::{assert_contrast, interface_sources};

/// Where `line` uses egui's own combo box or check box, which the theme replaces.
fn egui_widget(line: &str) -> Option<&'static str> {
    const WIDGETS: [&str; 5] = [
        "egui::ComboBox",
        "ComboBox::",
        ".checkbox(",
        "egui::Checkbox",
        "Checkbox::",
    ];
    WIDGETS.into_iter().find(|widget| line.contains(widget))
}

#[test]
fn req_editor_210_no_pane_uses_egui_s_combo_box_or_check_box() {
    let mut found = Vec::new();
    for path in interface_sources() {
        let text = std::fs::read_to_string(&path).expect("the file can be read");
        for (number, line) in text.lines().enumerate() {
            if let Some(widget) = egui_widget(line) {
                found.push(format!("{}:{}: {widget}", path.display(), number + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "egui's own widgets in place of the theme's:\n{}",
        found.join("\n")
    );
}

#[test]
fn req_editor_210_the_check_finds_egui_s_widgets() {
    assert!(egui_widget("egui::ComboBox::from_id_salt(name)").is_some());
    assert!(egui_widget("ui.checkbox(&mut on, \"Bloom\");").is_some());
    assert!(egui_widget("ui.add(egui::Checkbox::new(&mut on, \"\"))").is_some());
    assert!(egui_widget("WidgetInfo::labeled(Role::ComboBox, true, name)").is_none());
    assert!(egui_widget("theme::check_box(ui, &mut on, name, false)").is_none());
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fruit {
    Apple,
    Pear,
    Quince,
}

const FRUITS: [(Fruit, &str); 3] = [
    (Fruit::Apple, "Apple"),
    (Fruit::Pear, "Pear"),
    (
        Fruit::Quince,
        "Quince, a long name that does not fit in the box",
    ),
];

/// What the widgets of the tests below change.
struct Choices {
    fruit: Fruit,
    flag: bool,
}

fn widgets_harness(width: f32) -> Harness<'static, Choices> {
    Harness::builder()
        .with_size(egui::vec2(width, 120.0))
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, choices: &mut Choices| {
                egui::Frame::new()
                    .fill(BG_PANEL)
                    .inner_margin(SPACE_12)
                    .show(ui, |ui| {
                        theme::choose(ui, "Fruit", &mut choices.fruit, &FRUITS, Some(140.0));
                        theme::check_box_text(ui, &mut choices.flag, "Ripe");
                    });
            },
            Choices {
                fruit: Fruit::Apple,
                flag: false,
            },
        )
}

#[test]
fn req_editor_210_a_drop_down_chooses_and_cuts_its_value() {
    let mut harness = widgets_harness(260.0);
    harness.run();
    let value = |harness: &Harness<'_, Choices>| harness.get_by_label("Fruit").value();
    assert_eq!(value(&harness).as_deref(), Some("Apple"));
    let width = harness.get_by_label("Fruit").rect().width();
    assert!((width - 140.0).abs() < 0.5, "{width}");

    harness.get_by_label("Fruit").click();
    harness.run();
    harness.get_by_label(FRUITS[2].1).click();
    harness.run();
    assert_eq!(harness.state().fruit, Fruit::Quince);
    // The whole value is told to assistive technology; the box keeps its width and cuts it.
    assert_eq!(value(&harness).as_deref(), Some(FRUITS[2].1));
    let width = harness.get_by_label("Fruit").rect().width();
    assert!((width - 140.0).abs() < 0.5, "{width}");
    // The list closed.
    assert!(harness.query_by_label("Pear").is_none());
}

#[test]
fn req_editor_211_check_boxes_turn_over_by_their_text() {
    let mut harness = widgets_harness(260.0);
    harness.run();
    let ripe = harness.get_by_label("Ripe");
    assert_eq!(
        ripe.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::False)
    );
    let rect = harness.get_by_label("Ripe").rect();
    // A click on the text, at the right of the box.
    harness.hover_at(egui::pos2(rect.right() - 4.0, rect.center().y));
    harness.event(egui::Event::PointerButton {
        pos: egui::pos2(rect.right() - 4.0, rect.center().y),
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.event(egui::Event::PointerButton {
        pos: egui::pos2(rect.right() - 4.0, rect.center().y),
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    assert!(harness.state().flag);
    let ripe = harness.get_by_label("Ripe");
    assert_eq!(
        ripe.accesskit_node().toggled(),
        Some(egui::accesskit::Toggled::True)
    );
}

#[test]
fn req_editor_212_the_primary_button_keeps_its_contrast() {
    for (state, fill) in [
        ("rest", ACCENT_FILL),
        ("pressed", theme::primary_pressed_fill()),
    ] {
        assert_contrast(state, TEXT_PRIMARY, fill, 4.5);
    }
    assert_contrast("secondary", TEXT_PRIMARY, BG_RAISED, 4.5);
}

/// A long path, which a field of 220 points cuts.
const LONG_PATH: &str = "/Users/someone/Developer/Projects/games/a-long-repository/demo/project";

/// What the text fields of the tests below edit, and the style that the first one got.
#[derive(Default)]
struct Texts {
    name: String,
    path: String,
    style: Option<egui::widget_style::TextEditStyle>,
}

fn name_id() -> egui::Id {
    egui::Id::unique("name field")
}

fn path_id() -> egui::Id {
    egui::Id::unique("path field")
}

fn fields_harness() -> Harness<'static, Texts> {
    Harness::builder()
        .with_size(egui::vec2(320.0, 120.0))
        .with_context_setup(install_theme)
        .build_ui_state(
            |ui, texts: &mut Texts| {
                ui.horizontal(|ui| {
                    ui.label("Title");
                    let field = theme::TextField::new(&mut texts.name)
                        .id(name_id())
                        .width(220.0);
                    field.show(ui).accessible_name("Name");
                });
                let field = theme::TextField::new(&mut texts.path)
                    .id(path_id())
                    .width(220.0)
                    .cut(theme::Cut::Middle);
                field.show(ui).accessible_name("Path");
                let classes = egui::class::Classes::default();
                texts.style = Some(ui.widget_style(name_id(), &classes));
            },
            Texts {
                name: "Gate".to_owned(),
                path: LONG_PATH.to_owned(),
                style: None,
            },
        )
}

#[test]
fn req_editor_254_text_is_centred_and_the_focus_ring_is_the_accent() {
    let mut harness = fields_harness();
    harness.run();
    let style = harness.state().style.clone().expect("a style");
    assert_eq!(style.atom_layout.align2, Some(egui::Align2::LEFT_CENTER));
    assert_eq!(style.atom_layout.frame.stroke.color, LINE_STRONG);

    harness.get_by_label("Name").click();
    harness.run();
    harness.run();
    let style = harness.state().style.clone().expect("a style");
    let ring = style.atom_layout.frame.stroke;
    assert_eq!((ring.color, ring.width), (ACCENT, FOCUS_RING_WIDTH));
    // The wider ring takes its room from the margin: the text does not move.
    let margin = style.atom_layout.frame.inner_margin.left + ring.width as i8;
    assert_eq!(margin, theme_padding());
}

/// The padding of text fields: the theme's padding of buttons.
fn theme_padding() -> i8 {
    let ctx = egui::Context::default();
    install_theme(&ctx);
    ctx.style_of(egui::Theme::Dark).spacing.button_padding.x as i8
}

#[test]
fn req_editor_254_a_long_text_is_cut_until_the_field_has_the_focus() {
    let mut harness = fields_harness();
    harness.run();
    // The field keeps the whole path, and tells it to assistive technology.
    assert_eq!(
        harness.get_by_label("Path").value().as_deref(),
        Some(LONG_PATH)
    );
    assert_eq!(harness.state().path, LONG_PATH);

    harness.get_by_label("Path").click();
    harness.run();
    harness.run();
    let state = egui::TextEdit::load_state(&harness.ctx, path_id()).expect("a state");
    let cursor = state.cursor.char_range().expect("a cursor");
    let end = egui::text::CharIndex(LONG_PATH.chars().count());
    assert_eq!(cursor.primary.index, end, "at the end");
    assert_eq!(harness.state().path, LONG_PATH, "nothing was lost");
}

/// Every state of the theme's widgets, side by side; the drop-downs last, so that the open
/// list covers nothing.
fn widget_sheet(ui: &mut egui::Ui) {
    ui.spacing_mut().item_spacing = egui::vec2(SPACE_12, SPACE_12);
    ui.horizontal(|ui| {
        theme::button(ui, "Save", theme::ButtonKind::Primary);
        theme::button(ui, "Cancel", theme::ButtonKind::Secondary);
        theme::button(ui, "Don't Save", theme::ButtonKind::Secondary);
        ui.add_enabled_ui(false, |ui| {
            theme::button(ui, "Disabled", theme::ButtonKind::Primary);
        });
    });
    ui.horizontal(|ui| {
        let (mut off, mut on) = (false, true);
        theme::check_box(ui, &mut off, "Off", false);
        theme::check_box(ui, &mut on, "On", false);
        theme::check_box(ui, &mut off, "Mixed", true);
        ui.add_enabled_ui(false, |ui| {
            theme::check_box(ui, &mut on, "Disabled on", false);
            theme::check_box(ui, &mut off, "Disabled off", false);
        });
        theme::check_box_text(ui, &mut on, "With a text");
    });
    let (mut name, mut path) = ("My Project".to_owned(), LONG_PATH.to_owned());
    ui.horizontal(|ui| {
        ui.label("Name");
        let field = theme::TextField::new(&mut name).width(140.0);
        field.show(ui).accessible_name("Project name");
        ui.label("Location");
        let field = theme::TextField::new(&mut path).width(220.0);
        let field = field.cut(theme::Cut::Middle);
        field.show(ui).accessible_name("Project location");
    });
    let mut fruit = Fruit::Pear;
    let mut long = Fruit::Quince;
    ui.horizontal(|ui| {
        theme::choose(ui, "Short", &mut fruit, &FRUITS, Some(160.0));
        theme::choose(ui, "Long", &mut long, &FRUITS, Some(160.0));
        ui.add_enabled_ui(false, |ui| {
            theme::choose(ui, "Disabled", &mut fruit, &FRUITS, Some(120.0));
        });
    });
}

#[test]
fn req_editor_210_the_widgets_match_the_snapshot() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(560.0, 300.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui(|ui| {
            ui.painter().rect_filled(ui.max_rect(), 0, BG_PANEL);
            egui::Frame::new()
                .fill(BG_PANEL)
                .inner_margin(SPACE_16)
                .show(ui, widget_sheet);
        });
    harness.run();
    // The list of the first drop-down, open over the rest.
    harness.get_by_label("Short").click();
    harness.run();
    harness.snapshot("theme_widgets");
}
