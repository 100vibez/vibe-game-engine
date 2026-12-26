//! The buttons of the theme's dialogs (REQ-EDITOR-212): the primary action filled with
//! [`ACCENT_FILL`], the others raised like any button, all of one height and of at least one
//! width, in a row at the right of the dialog; and the frame and the title of a dialog.

use egui::{Response, Sense, Ui, WidgetInfo};

use super::drop_down::paint_text;
use super::fonts::semibold;
use super::style::{BODY_SIZE, HEADING_SIZE};
use super::tokens::{
    ACCENT, ACCENT_FILL, BG_ACTIVE, BG_HOVER, BG_RAISED, FOCUS_RING_WIDTH, LINE_STRONG,
    RADIUS_FIELD, RADIUS_WINDOW, SELECTION, SHADOW, SPACE_16, SPACE_24, SPACE_8, TEXT_DISABLED,
    TEXT_PRIMARY,
};
use super::{icon_font, tokens::ICON_SIZE_PLAY};

/// The height of a button of a dialog.
pub const DIALOG_BUTTON_HEIGHT: f32 = 28.0;
/// The narrowest button of a dialog.
const DIALOG_BUTTON_WIDTH: f32 = 84.0;
/// How far the primary button moves towards the selection while it is pressed.
const PRIMARY_PRESSED: f32 = 0.35;
/// The width of a dialog.
pub const DIALOG_WIDTH: f32 = 440.0;

/// What a button does in its dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    /// The action the dialog is for, which Enter also takes: filled with the accent. A
    /// dialog has at most one.
    Primary,
    /// The primary action while it cannot be taken, such as for a name that is not allowed.
    PrimaryOff,
    /// Any other action, such as Cancel.
    Secondary,
}

/// A button of a dialog with `text`.
pub fn button(ui: &mut Ui, text: &str, kind: ButtonKind) -> Response {
    sized_button(ui, text, kind, DIALOG_BUTTON_HEIGHT, DIALOG_BUTTON_WIDTH)
}

/// A secondary button beside a field, such as Browse...: as high as `least.y`, the field's
/// height, and at least as wide as `least.x`.
pub fn field_button(ui: &mut Ui, text: &str, least: egui::Vec2) -> Response {
    sized_button(ui, text, ButtonKind::Secondary, least.y, least.x)
}

/// A button with `text` of `height` and at least `least_width`.
fn sized_button(
    ui: &mut Ui,
    text: &str,
    kind: ButtonKind,
    height: f32,
    least_width: f32,
) -> Response {
    let font = egui::FontId::proportional(BODY_SIZE);
    let text_width = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, TEXT_PRIMARY)
        .size()
        .x;
    let width = (text_width + SPACE_16 * 2.0).max(least_width);
    let size = egui::vec2(width, height);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, enabled, text));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let (fill, line) = look(&response, kind, enabled);
    let painter = ui.painter();
    painter.rect(rect, RADIUS_FIELD, fill, line, egui::StrokeKind::Inside);
    let colour = if enabled { TEXT_PRIMARY } else { TEXT_DISABLED };
    let galley_width = text_width.min(rect.width());
    let left = rect.center().x - galley_width / 2.0;
    paint_text(ui, rect.with_min_x(left), text, colour);
    response
}

/// The fill and the outline of a button in the state of `response`.
fn look(response: &Response, kind: ButtonKind, enabled: bool) -> (egui::Color32, egui::Stroke) {
    let pressed = response.is_pointer_button_down_on();
    let hovered = response.hovered();
    let focus = egui::Stroke::new(FOCUS_RING_WIDTH, ACCENT);
    let fill = match kind {
        ButtonKind::PrimaryOff => BG_RAISED,
        ButtonKind::Primary if !enabled => BG_RAISED,
        ButtonKind::Primary if pressed => ACCENT_FILL.lerp_to_gamma(SELECTION, PRIMARY_PRESSED),
        ButtonKind::Primary => ACCENT_FILL,
        ButtonKind::Secondary if pressed && enabled => BG_ACTIVE,
        ButtonKind::Secondary if hovered && enabled => BG_HOVER,
        ButtonKind::Secondary => BG_RAISED,
    };
    // Under the pointer the primary button keeps its fill and takes an outline of the
    // accent: a lighter fill would take its text under 4.5:1.
    let line = if response.has_focus() {
        focus
    } else if kind == ButtonKind::Primary && enabled && hovered {
        egui::Stroke::new(1.0, ACCENT)
    } else if kind == ButtonKind::Primary && enabled {
        egui::Stroke::new(1.0, fill)
    } else {
        egui::Stroke::new(1.0, LINE_STRONG)
    };
    (fill, line)
}

/// The colour of the primary button while it is pressed, for the test of its contrast.
#[must_use]
pub fn primary_pressed_fill() -> egui::Color32 {
    ACCENT_FILL.lerp_to_gamma(SELECTION, PRIMARY_PRESSED)
}

/// The row of buttons of a dialog: `left` at its left edge, such as Don't Save, and `right`
/// at its right edge, from the right, so that the primary button comes first. Returns the
/// text of the button that was clicked.
pub fn button_row<'a>(
    ui: &mut Ui,
    left: &[(&'a str, ButtonKind)],
    right: &[(&'a str, ButtonKind)],
) -> Option<&'a str> {
    ui.add_space(SPACE_8);
    let size = egui::vec2(ui.available_width(), DIALOG_BUTTON_HEIGHT);
    let layout = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        ui.spacing_mut().item_spacing.x = SPACE_8;
        let at_left = buttons(ui, left);
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        let at_right = ui.with_layout(layout, |ui| buttons(ui, right)).inner;
        at_left.or(at_right)
    })
    .inner
}

/// The buttons `list` in the layout of `ui`. Returns the text of the one clicked.
fn buttons<'a>(ui: &mut Ui, list: &[(&'a str, ButtonKind)]) -> Option<&'a str> {
    let mut clicked = None;
    for (text, kind) in list {
        let is_on = *kind != ButtonKind::PrimaryOff;
        let shown = ui.add_enabled_ui(is_on, |ui| button(ui, text, *kind));
        if shown.inner.clicked() {
            clicked = Some(*text);
        }
    }
    clicked
}

/// The frame of a dialog: raised, with the outline, the corners and the shadow of windows.
#[must_use]
pub fn dialog_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(BG_RAISED)
        .stroke(egui::Stroke::new(1.0, LINE_STRONG))
        .corner_radius(RADIUS_WINDOW)
        .shadow(SHADOW)
        .inner_margin(SPACE_24 - SPACE_8 / 2.0)
}

/// The title of a dialog in heading type, after the icon `icon` in `colour`.
pub fn dialog_title(ui: &mut Ui, icon: char, colour: egui::Color32, title: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = SPACE_8;
        ui.label(
            egui::RichText::new(icon)
                .font(icon_font(ICON_SIZE_PLAY, false))
                .color(colour),
        );
        let title = egui::RichText::new(title)
            .font(egui::FontId::new(HEADING_SIZE, semibold()))
            .color(TEXT_PRIMARY);
        ui.label(title);
    });
}
