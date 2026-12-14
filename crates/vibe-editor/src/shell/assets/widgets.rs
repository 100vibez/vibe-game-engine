//! Small controls of the Assets pane's toolbar and menus, drawn with the theme's tokens: a
//! button with an icon and a word, an icon button, a segmented pair, a pill and a menu item.
//!
//! Each control keeps an accessible name of words only, so that a test and a screen reader
//! find it by what it says, not by the code point of its icon.

use egui::{Align2, Color32, CornerRadius, Rect, Response, Role, Sense, Stroke, Ui, WidgetInfo};

use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The width of a square icon button, in points (`docs/editor/design.md`, "Icons").
pub(super) const ICON_BUTTON_WIDTH: f32 = 26.0;
/// The space between an icon and its word, in points.
const ICON_GAP: f32 = tokens::SPACE_6;
/// The width of an item of a menu, in points.
const MENU_WIDTH: f32 = 180.0;
/// The size of the caret of a pill, in points.
const CARET_SIZE: f32 = 10.0;

/// The fill of a control without a frame in the state of `response`: none at rest.
fn quiet_fill(response: &Response, selected: bool) -> Option<Color32> {
    if response.is_pointer_button_down_on() {
        Some(tokens::BG_ACTIVE)
    } else if selected {
        Some(tokens::BG_ACTIVE)
    } else if response.hovered() {
        Some(tokens::BG_HOVER)
    } else {
        None
    }
}

/// Paints the focus ring of the accent around `rect` when the keyboard moved the focus to it.
fn focus_ring(ui: &Ui, response: &Response, rect: Rect, radius: u8) {
    if response.has_focus() {
        let ring = Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT);
        ui.painter()
            .rect_stroke(rect, radius, ring, egui::StrokeKind::Inside);
    }
}

/// A square button that shows `glyph`, with `name` as its tooltip and accessible name.
pub(super) fn icon_button(ui: &mut Ui, glyph: char, name: &str) -> Response {
    let size = egui::vec2(ICON_BUTTON_WIDTH, tokens::ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), name));
    if ui.is_rect_visible(rect) {
        if let Some(fill) = quiet_fill(&response, false) {
            ui.painter().rect_filled(rect, tokens::RADIUS_FIELD, fill);
        }
        let colour = if response.hovered() {
            tokens::TEXT_PRIMARY
        } else {
            tokens::TEXT_SECONDARY
        };
        paint_icon(ui, rect.center(), glyph, colour, false);
        focus_ring(ui, &response, rect, tokens::RADIUS_FIELD);
    }
    response.on_hover_text(name)
}

/// Paints `glyph` centred on `centre` at the size of icons of rows and toolbars.
pub(super) fn paint_icon(ui: &Ui, centre: egui::Pos2, glyph: char, colour: Color32, fill: bool) {
    ui.painter().text(
        centre,
        Align2::CENTER_CENTER,
        glyph,
        theme::icon_font(tokens::ICON_SIZE, fill),
        colour,
    );
}

/// A button of the theme with an icon and a word, such as Import.
pub(super) fn text_button(ui: &mut Ui, glyph: char, word: &str, tooltip: &str) -> Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let galley = ui
        .painter()
        .layout_no_wrap(word.to_owned(), font, tokens::TEXT_PRIMARY);
    let padding = tokens::SPACE_8;
    let width = padding * 2.0 + tokens::ICON_SIZE + ICON_GAP + galley.size().x;
    let size = egui::vec2(width, tokens::ROW_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), word));
    if ui.is_rect_visible(rect) {
        let visuals = ui.style().interact(&response);
        ui.painter().rect(
            rect,
            tokens::RADIUS_FIELD,
            visuals.weak_bg_fill,
            visuals.bg_stroke,
            egui::StrokeKind::Inside,
        );
        let icon_centre = egui::pos2(
            rect.left() + padding + tokens::ICON_SIZE / 2.0,
            rect.center().y,
        );
        paint_icon(ui, icon_centre, glyph, tokens::TEXT_SECONDARY, false);
        let text_left = rect.left() + padding + tokens::ICON_SIZE + ICON_GAP;
        let top = rect.center().y - galley.size().y / 2.0;
        ui.painter()
            .galley(egui::pos2(text_left, top), galley, tokens::TEXT_PRIMARY);
    }
    response.on_hover_text(tooltip)
}

/// One choice of a segmented control: its icon and its name.
pub(super) struct Segment<'a> {
    pub glyph: char,
    pub name: &'a str,
}

/// Icon buttons side by side in one inset group, the chosen one raised. Returns the index of
/// the segment clicked.
pub(super) fn segmented(ui: &mut Ui, segments: &[Segment<'_>], chosen: usize) -> Option<usize> {
    let size = egui::vec2(
        ICON_BUTTON_WIDTH * segments.len() as f32,
        tokens::ROW_HEIGHT,
    );
    let (group, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    painter.rect(
        group,
        tokens::RADIUS_FIELD,
        tokens::BG_INPUT,
        Stroke::new(1.0, tokens::LINE_SUBTLE),
        egui::StrokeKind::Inside,
    );
    let mut clicked = None;
    for (index, segment) in segments.iter().enumerate() {
        let min = group.min + egui::vec2(ICON_BUTTON_WIDTH * index as f32, 0.0);
        let rect = Rect::from_min_size(min, egui::vec2(ICON_BUTTON_WIDTH, tokens::ROW_HEIGHT));
        let id = ui.scope_id().with(("segment", segment.name));
        let response = ui.interact(rect, id, Sense::click());
        let selected = index == chosen;
        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), selected, segment.name)
        });
        if let Some(fill) = quiet_fill(&response, selected) {
            ui.painter().rect_filled(rect.shrink(2.0), 3, fill);
        }
        let colour = if selected || response.hovered() {
            tokens::TEXT_PRIMARY
        } else {
            tokens::TEXT_SECONDARY
        };
        paint_icon(ui, rect.center(), segment.glyph, colour, false);
        focus_ring(ui, &response, rect, tokens::RADIUS_FIELD);
        if response.on_hover_text(segment.name).clicked() {
            clicked = Some(index);
        }
    }
    clicked
}

/// A rounded pill with an icon, a word and a caret, which opens a menu. `active` tints it
/// with the accent, to show that it narrows what the pane shows.
pub(super) fn pill(ui: &mut Ui, glyph: char, word: &str, active: bool) -> Response {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let text_colour = if active {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    let galley = ui
        .painter()
        .layout_no_wrap(word.to_owned(), font, text_colour);
    let padding = tokens::SPACE_8;
    let width = padding * 2.0 + tokens::ICON_SIZE + ICON_GAP * 2.0 + galley.size().x + CARET_SIZE;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, tokens::ROW_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, ui.is_enabled(), word));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    let radius = CornerRadius::same((tokens::ROW_HEIGHT / 2.0) as u8);
    let (fill, outline) = if active {
        (tokens::SELECTION, tokens::ACCENT)
    } else if response.hovered() {
        (tokens::BG_HOVER, tokens::LINE_STRONG)
    } else {
        (tokens::BG_RAISED, tokens::LINE_STRONG)
    };
    ui.painter().rect(
        rect,
        radius,
        fill,
        Stroke::new(1.0, outline),
        egui::StrokeKind::Inside,
    );
    paint_pill_content(ui, rect, glyph, galley, active);
    response
}

/// The icon, the word and the caret of a pill.
fn paint_pill_content(
    ui: &Ui,
    rect: Rect,
    glyph: char,
    galley: std::sync::Arc<egui::Galley>,
    active: bool,
) {
    let (icon_colour, text_colour) = if active {
        (tokens::ACCENT, tokens::TEXT_PRIMARY)
    } else {
        (tokens::TEXT_SECONDARY, tokens::TEXT_SECONDARY)
    };
    let mut x = rect.left() + tokens::SPACE_8;
    paint_icon(
        ui,
        egui::pos2(x + tokens::ICON_SIZE / 2.0, rect.center().y),
        glyph,
        icon_colour,
        false,
    );
    x += tokens::ICON_SIZE + ICON_GAP;
    let top = rect.center().y - galley.size().y / 2.0;
    let text_width = galley.size().x;
    ui.painter().galley(egui::pos2(x, top), galley, text_colour);
    x += text_width + ICON_GAP;
    ui.painter().text(
        egui::pos2(x + CARET_SIZE / 2.0, rect.center().y),
        Align2::CENTER_CENTER,
        icons::COLLAPSE,
        theme::icon_font(CARET_SIZE, false),
        text_colour,
    );
}

/// An item of a menu over the menu's width: the icon of a kind in its colour and a word; the
/// chosen one has the fill of the selection and a bar of the accent at its left.
pub(super) fn menu_item(
    ui: &mut Ui,
    glyph: char,
    colour: Color32,
    word: &str,
    checked: bool,
) -> Response {
    let width = MENU_WIDTH;
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, tokens::ROW_HEIGHT), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::MenuItem, ui.is_enabled(), checked, word));
    if !ui.is_rect_visible(rect) {
        return response;
    }
    if checked {
        ui.painter()
            .rect_filled(rect, tokens::RADIUS_FIELD, tokens::SELECTION);
        let bar = Rect::from_min_size(rect.min, egui::vec2(2.0, rect.height()));
        ui.painter().rect_filled(bar, 1, tokens::ACCENT);
    } else if response.hovered() {
        ui.painter()
            .rect_filled(rect, tokens::RADIUS_FIELD, tokens::BG_HOVER);
    }
    let left = rect.left() + tokens::SPACE_6;
    paint_icon(
        ui,
        egui::pos2(left + tokens::ICON_SIZE / 2.0, rect.center().y),
        glyph,
        colour,
        false,
    );
    ui.painter().text(
        egui::pos2(left + tokens::ICON_SIZE + tokens::SPACE_8, rect.center().y),
        Align2::LEFT_CENTER,
        word,
        egui::TextStyle::Button.resolve(ui.style()),
        tokens::TEXT_PRIMARY,
    );
    response
}
