//! egui's style from the tokens of the theme: the type scale, the spacing, and how every
//! widget looks in each of its states.

use egui::style::{ScrollStyle, Selection, WidgetVisuals, Widgets};
use egui::{CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Visuals};

use super::fonts::semibold;
use super::tokens::{
    ACCENT, BG_ACTIVE, BG_BASE, BG_HOVER, BG_INPUT, BG_PANEL, BG_RAISED, BG_STRIPE, FIELD_HEIGHT,
    FOCUS_RING_WIDTH, LINE_STRONG, LINE_SUBTLE, RADIUS_FIELD, RADIUS_MENU, RADIUS_WINDOW,
    SELECTION, SHADOW, SPACE_12, SPACE_2, SPACE_6, SPACE_8, STATE_ERROR, STATE_WARNING,
    TEXT_DISABLED, TEXT_PRIMARY, TEXT_SECONDARY, TREE_INDENT,
};

/// The size of body text, in points: rows, fields, menus, buttons.
pub const BODY_SIZE: f32 = 12.5;
/// The size of small text: the status bar, kinds under tiles, secondary lines.
pub const SMALL_SIZE: f32 = 11.0;
/// The size of headings: titles of dialogs and of empty states.
pub const HEADING_SIZE: f32 = 14.0;
/// The size of monospace text: the Console, statistics, paths.
pub const MONO_SIZE: f32 = 12.0;

/// The text style of the headers of sections and of the titles of toasts: Inter SemiBold at
/// the size of body text.
#[must_use]
pub fn section() -> TextStyle {
    TextStyle::Name("Section".into())
}

/// Applies the theme to `style`.
pub(super) fn apply(style: &mut egui::Style) {
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(SMALL_SIZE)),
        (TextStyle::Body, FontId::proportional(BODY_SIZE)),
        (TextStyle::Button, FontId::proportional(BODY_SIZE)),
        (TextStyle::Heading, FontId::new(HEADING_SIZE, semibold())),
        (
            TextStyle::Monospace,
            FontId::new(MONO_SIZE, FontFamily::Monospace),
        ),
        (section(), FontId::new(BODY_SIZE, semibold())),
    ]
    .into();
    spacing(&mut style.spacing);
    style.interaction.tooltip_delay = 0.5;
    style.visuals = visuals();
}

fn spacing(spacing: &mut egui::style::Spacing) {
    spacing.item_spacing = egui::vec2(SPACE_8, SPACE_2);
    spacing.button_padding = egui::vec2(SPACE_6, SPACE_2);
    spacing.interact_size.y = FIELD_HEIGHT;
    spacing.indent = TREE_INDENT;
    spacing.icon_width = 14.0;
    spacing.icon_width_inner = 8.0;
    spacing.icon_spacing = SPACE_6;
    spacing.menu_margin = Margin::same(SPACE_6 as i8);
    spacing.window_margin = Margin::same(SPACE_12 as i8);
    spacing.scroll = ScrollStyle {
        bar_width: SPACE_8,
        floating_width: SPACE_2 * 2.0,
        ..ScrollStyle::floating()
    };
}

/// A widget in one state: its fill, its outline and the colour of its text.
fn widget(fill: egui::Color32, outline: Stroke, text: egui::Color32) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: fill,
        weak_bg_fill: fill,
        bg_stroke: outline,
        corner_radius: CornerRadius::same(RADIUS_FIELD),
        fg_stroke: Stroke::new(1.0, text),
        expansion: 0.0,
    }
}

/// The widgets in each state. A focused widget is drawn as `active`, so its outline is the
/// focus ring of the accent. `weak_bg_fill` fills buttons; `bg_fill` fills the boxes of check
/// boxes and radio buttons and the rails of sliders, which need to stand out of the pane.
fn widgets() -> Widgets {
    let mut noninteractive = widget(BG_PANEL, Stroke::new(1.0, LINE_SUBTLE), TEXT_PRIMARY);
    noninteractive.corner_radius = CornerRadius::same(RADIUS_MENU);
    Widgets {
        noninteractive,
        inactive: WidgetVisuals {
            bg_fill: TEXT_DISABLED,
            ..widget(BG_RAISED, Stroke::new(1.0, LINE_STRONG), TEXT_PRIMARY)
        },
        hovered: WidgetVisuals {
            bg_fill: TEXT_DISABLED,
            ..widget(BG_HOVER, Stroke::new(1.0, TEXT_DISABLED), TEXT_PRIMARY)
        },
        active: widget(
            BG_ACTIVE,
            Stroke::new(FOCUS_RING_WIDTH, ACCENT),
            TEXT_PRIMARY,
        ),
        open: widget(BG_ACTIVE, Stroke::new(1.0, LINE_STRONG), TEXT_PRIMARY),
    }
}

fn visuals() -> Visuals {
    let mut visuals = Visuals::dark();
    visuals.widgets = widgets();
    visuals.weak_text_color = Some(TEXT_SECONDARY);
    visuals.selection = Selection {
        bg_fill: SELECTION,
        stroke: Stroke::new(1.0, TEXT_PRIMARY),
    };
    visuals.hyperlink_color = ACCENT;
    visuals.faint_bg_color = BG_STRIPE;
    visuals.extreme_bg_color = BG_INPUT;
    visuals.text_edit_bg_color = Some(BG_INPUT);
    visuals.code.bg_color = BG_INPUT;
    visuals.warn_fg_color = STATE_WARNING;
    visuals.error_fg_color = STATE_ERROR;
    visuals.panel_fill = BG_BASE;
    visuals.window_fill = BG_RAISED;
    visuals.window_stroke = Stroke::new(1.0, LINE_STRONG);
    visuals.window_corner_radius = CornerRadius::same(RADIUS_WINDOW);
    visuals.window_shadow = SHADOW;
    visuals.menu_corner_radius = CornerRadius::same(RADIUS_MENU);
    visuals.popup_shadow = SHADOW;
    visuals.collapsing_header_frame = false;
    visuals.indent_has_left_vline = false;
    visuals.disabled_alpha = disabled_alpha();
    visuals
}

/// How much a disabled widget fades: text of [`TEXT_PRIMARY`] on [`BG_PANEL`] fades to about
/// the contrast of [`TEXT_DISABLED`].
fn disabled_alpha() -> f32 {
    let target = f32::from(TEXT_DISABLED.r() - BG_PANEL.r());
    let full = f32::from(TEXT_PRIMARY.r() - BG_PANEL.r());
    target / full
}
