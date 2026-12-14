//! PROTOTYPE (issue #661): the design language of the editor as egui style.
//!
//! Throwaway: it exists to make the mock-ups of the design document in the editor itself.

use std::sync::Arc;

use egui::{
    Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, TextStyle,
};

/// PROTOTYPE: a colour from 0xRRGGBB.
pub const fn hex_pub(rgb: u32) -> Color32 {
    hex(rgb)
}

const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Background of the window, the gaps between panes and the tab strips.
pub const BG_BASE: Color32 = hex(0x111214);
/// Body of a pane.
pub const BG_PANEL: Color32 = hex(0x1A1B1E);
/// Section headers, buttons, toolbars that sit on a pane.
pub const BG_RAISED: Color32 = hex(0x232428);
/// A widget under the pointer.
pub const BG_HOVER: Color32 = hex(0x2C2E33);
/// A widget being pressed.
pub const BG_ACTIVE: Color32 = hex(0x36383E);
/// Inset fields: text, numbers.
pub const BG_INPUT: Color32 = hex(0x131417);
/// Lines between parts of a pane.
pub const LINE_SUBTLE: Color32 = hex(0x2A2B30);
/// Outlines of fields.
pub const LINE_STRONG: Color32 = hex(0x3A3C42);
pub const TEXT: Color32 = hex(0xE6E7EA);
pub const TEXT_2: Color32 = hex(0xA0A3AA);
pub const TEXT_3: Color32 = hex(0x6E717A);
pub const ACCENT: Color32 = hex(0x4C8DFF);
pub const ACCENT_FILL: Color32 = hex(0x2F6FE0);
pub const SELECTION: Color32 = hex(0x244A80);
pub const AXIS_X: Color32 = hex(0xF0565C);
pub const AXIS_Y: Color32 = hex(0x7DC24B);
pub const AXIS_Z: Color32 = hex(0x4F8EF7);
pub const OK: Color32 = hex(0x4CC38A);
pub const WARN: Color32 = hex(0xF0B43C);
pub const ERROR: Color32 = hex(0xF2555A);
pub const PLAY: Color32 = hex(0xF08C2E);
pub const FOLDER: Color32 = hex(0xD9A54A);

pub const RADIUS: u8 = 4;
pub const ROW: f32 = 24.0;

const INTER: &[u8] = include_bytes!("../../assets/fonts/Inter-Regular.ttf");
const INTER_MEDIUM: &[u8] = include_bytes!("../../assets/fonts/Inter-Medium.ttf");
const INTER_SEMIBOLD: &[u8] = include_bytes!("../../assets/fonts/Inter-SemiBold.ttf");
const ICONS: &[u8] = include_bytes!("../../assets/icons/Phosphor.ttf");
const ICONS_FILL: &[u8] = include_bytes!("../../assets/icons/Phosphor-Fill.ttf");

pub fn medium() -> FontFamily {
    FontFamily::Name("medium".into())
}
pub fn semibold() -> FontFamily {
    FontFamily::Name("semibold".into())
}
/// The icon font alone: it maps a to z too (ligatures), so it is never a fallback of text.
pub fn icons() -> FontFamily {
    FontFamily::Name("icons".into())
}
pub fn icons_fill() -> FontFamily {
    FontFamily::Name("icons-fill".into())
}

/// Installs the fonts and the style.
pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(style);
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add("Inter", INTER);
    add("Inter Medium", INTER_MEDIUM);
    add("Inter SemiBold", INTER_SEMIBOLD);
    add("Icons", ICONS);
    add("Icons Fill", ICONS_FILL);
    add("JetBrains Mono NL", vibe_text::BUILTIN_FONT);
    let prop = fonts.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "Inter".into());
    let mono = fonts.families.entry(FontFamily::Monospace).or_default();
    mono.insert(0, "JetBrains Mono NL".into());
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for (family, first) in [
        (medium(), "Inter Medium"),
        (semibold(), "Inter SemiBold"),
        (icons_fill(), "Icons Fill"),
        (icons(), "Icons"),
    ] {
        let mut list = vec![first.to_owned()];
        list.extend(fallback.iter().cloned());
        fonts.families.insert(family, list);
    }
    ctx.set_fonts(fonts);
}

fn style(style: &mut egui::Style) {
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(11.0)),
        (TextStyle::Body, FontId::proportional(12.5)),
        (TextStyle::Button, FontId::proportional(12.5)),
        (TextStyle::Heading, FontId::new(14.0, semibold())),
        (TextStyle::Monospace, FontId::monospace(12.0)),
    ]
    .into();
    let s = &mut style.spacing;
    s.item_spacing = egui::vec2(6.0, 4.0);
    s.button_padding = egui::vec2(8.0, 3.0);
    s.interact_size = egui::vec2(24.0, 24.0);
    s.indent = 14.0;
    s.icon_width = 14.0;
    s.icon_width_inner = 8.0;
    s.menu_margin = egui::Margin::same(6);
    s.window_margin = egui::Margin::same(12);
    s.scroll.bar_width = 6.0;
    s.scroll.floating = true;
    s.combo_height = 300.0;
    visuals(&mut style.visuals);
}

fn widget(bg: Color32, stroke: Color32, fg: Color32) -> egui::style::WidgetVisuals {
    egui::style::WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(1.0, stroke),
        corner_radius: CornerRadius::same(RADIUS),
        fg_stroke: Stroke::new(1.0, fg),
        expansion: 0.0,
    }
}

fn visuals(v: &mut egui::Visuals) {
    v.dark_mode = true;
    v.panel_fill = BG_PANEL;
    v.window_fill = BG_RAISED;
    v.window_stroke = Stroke::new(1.0, LINE_STRONG);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.extreme_bg_color = BG_INPUT;
    v.text_edit_bg_color = Some(BG_INPUT);
    v.faint_bg_color = hex(0x1E1F23);
    v.override_text_color = None;
    v.weak_text_color = Some(TEXT_2);
    v.hyperlink_color = ACCENT;
    v.warn_fg_color = WARN;
    v.error_fg_color = ERROR;
    v.selection.bg_fill = SELECTION;
    v.selection.stroke = Stroke::new(1.0, TEXT);
    v.window_shadow = egui::Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    v.popup_shadow = v.window_shadow;
    v.collapsing_header_frame = false;
    v.indent_has_left_vline = false;
    v.striped = false;
    let w = &mut v.widgets;
    w.noninteractive = widget(BG_PANEL, LINE_SUBTLE, TEXT_2);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.inactive = widget(BG_RAISED, Color32::TRANSPARENT, TEXT);
    w.hovered = widget(BG_HOVER, LINE_STRONG, TEXT);
    w.active = widget(BG_ACTIVE, ACCENT, TEXT);
    w.open = widget(BG_ACTIVE, LINE_STRONG, TEXT);
}

/// An icon glyph as text of `size`, in `colour`.
pub fn icon(glyph: char, size: f32, colour: Color32) -> egui::RichText {
    egui::RichText::new(glyph.to_string())
        .font(FontId::new(size, icons()))
        .color(colour)
}

/// A filled icon glyph.
pub fn icon_fill(glyph: char, size: f32, colour: Color32) -> egui::RichText {
    egui::RichText::new(glyph.to_string())
        .font(FontId::new(size, icons_fill()))
        .color(colour)
}

/// An icon followed by text, as one piece of text for a label, a button or a tab.
pub fn icon_text(
    glyph: char,
    text: &str,
    size: f32,
    icon_colour: Color32,
    colour: Color32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::default();
    let icon_format = egui::TextFormat {
        font_id: FontId::new(size + 1.5, icons()),
        color: icon_colour,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(&glyph.to_string(), 0.0, icon_format);
    let text_format = egui::TextFormat {
        font_id: FontId::proportional(size),
        color: colour,
        valign: egui::Align::Center,
        ..Default::default()
    };
    job.append(text, 7.0, text_format);
    job
}

pub(crate) use super::icons as ic;
