//! Tests of the editor's theme: its tokens and their contrast (REQ-EDITOR-090), its type
//! (REQ-EDITOR-091), its icons (REQ-EDITOR-092) and the style of egui's widgets
//! (REQ-EDITOR-093). The theme's own widgets are tested in `theme_widgets.rs`.

use std::path::{Path, PathBuf};

use egui::{Color32, FontFamily, FontId, TextStyle};
use egui_kittest::Harness;
use vibe_editor::shell::theme::tokens::*;
use vibe_editor::shell::theme::{self, contrast_ratio, icon_font};
use vibe_editor::shell::{icons, install_theme};

/// A context with the theme, after one frame, so that its fonts are in use.
fn themed_context() -> egui::Context {
    let ctx = egui::Context::default();
    install_theme(&ctx);
    let mut output = ctx.run_ui(egui::RawInput::default(), |_| {});
    // Nothing draws these tests' frames.
    output.textures_delta.clear();
    ctx
}

pub(crate) fn assert_contrast(name: &str, a: Color32, b: Color32, at_least: f32) {
    let ratio = contrast_ratio(a, b);
    assert!(ratio >= at_least, "{name}: {ratio:.2} < {at_least}");
}

#[test]
fn req_editor_090_text_meets_its_contrast_target() {
    let text_surfaces = [
        ("panel", BG_PANEL),
        ("stripe", BG_STRIPE),
        ("input", BG_INPUT),
        ("raised", BG_RAISED),
        ("hover", BG_HOVER),
        ("selection", SELECTION),
        ("selection without focus", SELECTION_INACTIVE),
        ("base", BG_BASE),
        ("accent fill", ACCENT_FILL),
    ];
    for (surface, colour) in text_surfaces {
        assert_contrast(surface, TEXT_PRIMARY, colour, 4.5);
    }
    let secondary_surfaces = [
        ("panel", BG_PANEL),
        ("stripe", BG_STRIPE),
        ("raised", BG_RAISED),
        ("hover", BG_HOVER),
        ("selection", SELECTION),
        ("selection without focus", SELECTION_INACTIVE),
        ("base", BG_BASE),
    ];
    for (surface, colour) in secondary_surfaces {
        assert_contrast(surface, TEXT_SECONDARY, colour, 4.5);
    }
}

#[test]
fn req_editor_090_marks_and_outlines_meet_their_contrast_targets() {
    let marks = [
        ("accent", ACCENT),
        ("axis x", AXIS_X),
        ("axis y", AXIS_Y),
        ("axis z", AXIS_Z),
        ("success", STATE_SUCCESS),
        ("warning", STATE_WARNING),
        ("error", STATE_ERROR),
        ("play", STATE_PLAY),
        ("folder", KIND_FOLDER),
        ("mesh", KIND_MESH),
        ("light", KIND_LIGHT),
        ("camera", KIND_CAMERA),
        ("sky", KIND_SKY),
        ("character", KIND_CHARACTER),
        ("material", KIND_MATERIAL),
        ("sound", KIND_SOUND),
        ("texture", KIND_TEXTURE),
        ("scene", KIND_SCENE),
        ("gameplay", KIND_GAMEPLAY),
        ("physics", KIND_PHYSICS),
    ];
    for (mark, colour) in marks {
        assert_contrast(mark, colour, BG_PANEL, 3.0);
        assert_contrast(mark, TEXT_ON_KIND, colour, 4.5);
    }
    // The outline of fields and buttons, on the surfaces they sit on (WCAG 1.4.11), and the
    // box of a check box, which is filled.
    assert_contrast("outline on panel", LINE_STRONG, BG_PANEL, 3.0);
    assert_contrast("outline on raised", LINE_STRONG, BG_RAISED, 3.0);
    assert_contrast("check box on panel", TEXT_DISABLED, BG_PANEL, 3.0);
    assert_contrast("other kind on panel", KIND_OTHER, BG_PANEL, 3.0);
    assert_contrast("disabled on panel", TEXT_DISABLED, BG_PANEL, 3.0);
    assert_contrast("disabled on base", TEXT_DISABLED, BG_BASE, 3.0);
}

/// The ratios that `docs/editor/design.md` states in its table of colours.
#[test]
fn req_editor_090_the_ratios_of_the_design_page_hold() {
    let stated = [
        (BG_PANEL, BG_BASE, 1.09),
        (TEXT_PRIMARY, BG_STRIPE, 13.5),
        (TEXT_SECONDARY, BG_STRIPE, 7.6),
        (LINE_STRONG, BG_PANEL, 3.4),
        (LINE_STRONG, BG_RAISED, 3.0),
        (TEXT_PRIMARY, BG_PANEL, 13.9),
        (TEXT_PRIMARY, BG_INPUT, 14.9),
        (TEXT_SECONDARY, BG_PANEL, 7.8),
        (TEXT_SECONDARY, SELECTION, 4.5),
        (TEXT_SECONDARY, SELECTION_INACTIVE, 5.9),
        (TEXT_DISABLED, BG_PANEL, 3.5),
        (ACCENT, BG_PANEL, 5.4),
        (TEXT_PRIMARY, ACCENT_FILL, 4.7),
        (TEXT_PRIMARY, SELECTION, 8.1),
        (TEXT_PRIMARY, SELECTION_INACTIVE, 10.4),
        (AXIS_X, BG_PANEL, 5.1),
        (AXIS_Y, BG_PANEL, 8.0),
        (AXIS_Z, BG_PANEL, 5.4),
        (STATE_SUCCESS, BG_PANEL, 7.8),
        (STATE_WARNING, BG_PANEL, 9.3),
        (STATE_ERROR, BG_PANEL, 5.1),
        (STATE_PLAY, BG_PANEL, 7.0),
        (KIND_FOLDER, BG_PANEL, 7.7),
        (KIND_GAMEPLAY, BG_PANEL, 10.4),
        (KIND_PHYSICS, BG_PANEL, 9.0),
    ];
    for (a, b, ratio) in stated {
        let computed = contrast_ratio(a, b);
        assert!(
            (computed - ratio).abs() <= 0.1,
            "{a:?} on {b:?}: {computed:.2}, the page says {ratio}"
        );
    }
}

/// The source files of the interface, outside the theme, which defines the colours.
pub(crate) fn interface_sources() -> Vec<PathBuf> {
    let shell = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/shell");
    let mut files = Vec::new();
    let mut folders = vec![shell.clone()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(&folder).expect("the folder can be read") {
            let path = entry.expect("an entry").path();
            if path == shell.join("theme") {
                continue;
            }
            if path.is_dir() {
                folders.push(path);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }
    files
}

/// Where `line` makes a colour from literal numbers, such as `Color32::from_rgb(76, 175, 80)`.
fn literal_colour(line: &str) -> Option<&str> {
    const MAKERS: [&str; 6] = [
        "from_rgb(",
        "from_rgba_unmultiplied(",
        "from_rgba_premultiplied(",
        "from_gray(",
        "from_black_alpha(",
        "from_white_alpha(",
    ];
    MAKERS.iter().find_map(|maker| {
        let (_, after) = line.split_once(maker)?;
        let first = after.trim_start().chars().next()?;
        first.is_ascii_digit().then_some(*maker)
    })
}

#[test]
fn req_editor_090_no_pane_names_a_raw_colour() {
    let mut found = Vec::new();
    for path in interface_sources() {
        let text = std::fs::read_to_string(&path).expect("the file can be read");
        for (number, line) in text.lines().enumerate() {
            if let Some(maker) = literal_colour(line) {
                found.push(format!("{}:{}: {maker}…", path.display(), number + 1));
            }
        }
    }
    assert!(
        found.is_empty(),
        "colours that are not tokens:\n{}",
        found.join("\n")
    );
}

#[test]
fn req_editor_090_the_check_finds_a_literal_colour() {
    assert!(literal_colour("let c = egui::Color32::from_rgb(76, 175, 80);").is_some());
    assert!(literal_colour("Color32::from_gray( 24)").is_some());
    assert!(literal_colour("Color32::from_rgba_unmultiplied(r, g, b, a)").is_none());
    assert!(literal_colour("let c = tokens::BG_PANEL;").is_none());
}

/// The fonts of `family`, by name, as installed.
fn family(ctx: &egui::Context, family: &FontFamily) -> Vec<String> {
    ctx.fonts(|fonts| fonts.definitions().families[family].clone())
}

#[test]
fn req_editor_091_each_weight_is_a_family_of_its_own() {
    let ctx = themed_context();
    let firsts = [
        (FontFamily::Proportional, "Inter"),
        (theme::medium(), "Inter Medium"),
        (theme::semibold(), "Inter SemiBold"),
        (FontFamily::Monospace, "JetBrains Mono NL"),
    ];
    for (name, first) in firsts {
        let fonts = family(&ctx, &name);
        assert_eq!(fonts[0], first, "{name:?}");
        assert!(fonts.len() > 1, "{name:?} has egui's fonts as a fallback");
    }
    let width = |family: FontFamily| {
        let font = FontId::new(theme::BODY_SIZE, family);
        ctx.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap("Hierarchy".into(), font, Color32::WHITE)
                .size()
                .x
        })
    };
    let (regular, medium, semibold) = (
        width(FontFamily::Proportional),
        width(theme::medium()),
        width(theme::semibold()),
    );
    assert!(
        regular < medium && medium < semibold,
        "{regular} {medium} {semibold}"
    );
}

#[test]
fn req_editor_091_the_type_scale() {
    let ctx = themed_context();
    let style = ctx.global_style();
    let size = |text_style: &TextStyle| style.text_styles[text_style].clone();
    assert_eq!(size(&TextStyle::Body), FontId::proportional(12.5));
    assert_eq!(size(&TextStyle::Button), FontId::proportional(12.5));
    assert_eq!(size(&TextStyle::Small), FontId::proportional(11.0));
    assert_eq!(
        size(&TextStyle::Heading),
        FontId::new(14.0, theme::semibold())
    );
    assert_eq!(size(&TextStyle::Monospace), FontId::monospace(12.0));
    assert_eq!(
        size(&theme::section()),
        FontId::new(12.5, theme::semibold())
    );
}

#[test]
fn req_editor_092_the_icon_families_hold_only_the_icon_fonts() {
    let ctx = themed_context();
    assert_eq!(family(&ctx, &theme::icons()), ["Phosphor"]);
    assert_eq!(family(&ctx, &theme::icons_fill()), ["Phosphor Fill"]);
    let definitions = ctx.fonts(|fonts| fonts.definitions().clone());
    for (name, fonts) in &definitions.families {
        if *name == theme::icons() || *name == theme::icons_fill() {
            continue;
        }
        assert!(
            !fonts.iter().any(|font| font.starts_with("Phosphor")),
            "{name:?} holds an icon font"
        );
    }
}

#[test]
fn req_editor_092_every_icon_draws_in_both_weights() {
    let ctx = themed_context();
    for filled in [false, true] {
        let font = icon_font(ICON_SIZE, filled);
        for (constant, name, glyph) in icons::ALL {
            let has = ctx.fonts_mut(|fonts| fonts.has_glyph(&font, glyph));
            assert!(
                has,
                "{constant} (`{name}`) is not in the font, filled: {filled}"
            );
            let galley = ctx.fonts_mut(|fonts| {
                fonts.layout_no_wrap(glyph.to_string(), font.clone(), Color32::WHITE)
            });
            let drawn = galley
                .rows
                .iter()
                .flat_map(|row| &row.glyphs)
                .any(|placed| placed.uv_rect.size.x > 0.0 && placed.uv_rect.size.y > 0.0);
            assert!(
                drawn,
                "{constant} (`{name}`) covers no pixel, filled: {filled}"
            );
        }
    }
}

/// Every icon in both weights, with its constant and its official name.
fn contact_sheet(ui: &mut egui::Ui) {
    egui::Grid::new("icons")
        .num_columns(6)
        .spacing(egui::vec2(SPACE_12, SPACE_4))
        .show(ui, |ui| {
            for (index, (constant, name, glyph)) in icons::ALL.into_iter().enumerate() {
                let text = egui::RichText::new(format!("{constant}\n{name}")).small();
                let icon = |filled| {
                    let font = icon_font(ICON_SIZE_PLAY, filled);
                    egui::RichText::new(glyph).font(font).color(TEXT_PRIMARY)
                };
                ui.horizontal(|ui| {
                    ui.label(icon(false));
                    ui.label(icon(true));
                });
                ui.label(text.color(TEXT_SECONDARY));
                if index % 3 == 2 {
                    ui.end_row();
                }
            }
        });
}

#[test]
fn req_editor_092_the_contact_sheet_matches_the_snapshot() {
    let mut harness = Harness::builder()
        .with_size(egui::vec2(760.0, 940.0))
        .with_context_setup(install_theme)
        .renderer(crate::support::painter::renderer())
        .build_ui(|ui| {
            egui::Frame::new()
                .fill(BG_PANEL)
                .inner_margin(SPACE_12)
                .show(ui, contact_sheet);
        });
    harness.fit_contents();
    harness.snapshot("icon_contact_sheet");
}

#[test]
fn req_editor_093_widgets_take_the_tokens_in_each_state() {
    let ctx = themed_context();
    let style = ctx.global_style();
    let visuals = &style.visuals;
    let widgets = &visuals.widgets;
    assert_eq!(visuals.panel_fill, BG_BASE);
    assert_eq!(visuals.window_fill, BG_RAISED);
    assert_eq!(visuals.window_stroke.color, LINE_STRONG);
    assert_eq!(visuals.window_shadow, SHADOW);
    assert_eq!(visuals.popup_shadow, SHADOW);
    assert_eq!(visuals.text_edit_bg_color(), BG_INPUT);
    assert_eq!(widgets.inactive.weak_bg_fill, BG_RAISED);
    assert_eq!(widgets.hovered.weak_bg_fill, BG_HOVER);
    assert_eq!(widgets.inactive.bg_stroke.color, LINE_STRONG);
    assert_eq!(widgets.hovered.bg_stroke.color, LINE_STRONG);
    assert_eq!(widgets.inactive.bg_fill, TEXT_DISABLED);
    assert_eq!(widgets.active.weak_bg_fill, BG_ACTIVE);
    assert_eq!(widgets.active.bg_stroke, egui::Stroke::new(2.0, ACCENT));
    for state in [&widgets.inactive, &widgets.hovered, &widgets.active] {
        assert_eq!(state.corner_radius, egui::CornerRadius::same(RADIUS_FIELD));
        assert_eq!(state.fg_stroke.color, TEXT_PRIMARY);
    }
    assert_eq!(visuals.selection.bg_fill, SELECTION);
    assert_eq!(visuals.selection.stroke.color, TEXT_PRIMARY);
    assert_eq!(visuals.hyperlink_color, ACCENT);
    assert_eq!(visuals.weak_text_color(), TEXT_SECONDARY);
    let faded = visuals.disable(TEXT_PRIMARY);
    assert!(
        (0.3..0.5).contains(&(f32::from(faded.a()) / 255.0)),
        "{faded:?}"
    );
    assert_eq!(style.spacing.interact_size.y, FIELD_HEIGHT);
    assert_eq!(
        style.spacing.interact_size.y + style.spacing.item_spacing.y,
        ROW_HEIGHT
    );
    assert!(style.spacing.scroll.floating);
    assert_eq!(style.interaction.tooltip_delay, 0.5);
}
