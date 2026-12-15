//! The side of the project browser: the editor's mark, name and version, and the two pages,
//! Recent Projects and New Project.

use egui::{pos2, vec2, Align2, CornerRadius, FontId, Rect, Role, Sense, Stroke, Ui, WidgetInfo};

use super::Page;
use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The width of the side, in points.
pub(super) const WIDTH: f32 = 224.0;
/// The size of the mark's tile, in points.
const MARK_SIZE: f32 = 36.0;
/// The size of the mark's icon, in points.
const MARK_ICON_SIZE: f32 = 22.0;
/// The size of the editor's name, in points.
const NAME_SIZE: f32 = 15.0;
/// The height of an item of the pages, in points.
const ITEM_HEIGHT: f32 = 32.0;

/// The name of the editor, beside its mark.
const EDITOR_NAME: &str = "Vibe Editor";

/// Draws the side in `rect`, whose top left corner is rounded as the browser is, and lets a
/// click choose the page.
pub(super) fn show(ui: &mut Ui, rect: Rect, radius: u8, page: &mut Page) {
    let corners = CornerRadius {
        nw: radius,
        sw: radius,
        ne: 0,
        se: 0,
    };
    ui.painter().rect_filled(rect, corners, tokens::BG_BASE);
    let line_x = rect.right() - 0.5;
    ui.painter().vline(
        line_x,
        rect.y_range(),
        Stroke::new(1.0, tokens::LINE_SUBTLE),
    );
    let inner = rect.shrink2(vec2(tokens::SPACE_12, tokens::SPACE_24));
    let mark_bottom = mark(ui, inner.left_top());
    let mut top = mark_bottom + tokens::SPACE_24;
    for (item, glyph, name) in [
        (Page::Projects, icons::PROJECT, "Recent Projects"),
        (Page::Create, icons::ADD, "New Project"),
    ] {
        let item_rect =
            Rect::from_min_size(pos2(inner.left(), top), vec2(inner.width(), ITEM_HEIGHT));
        if page_item(ui, item_rect, glyph, name, *page == item) {
            *page = item;
        }
        top += ITEM_HEIGHT + tokens::SPACE_2;
    }
}

/// The mark in a tile of the accent, the editor's name and its version. Returns the bottom.
fn mark(ui: &Ui, left_top: egui::Pos2) -> f32 {
    let tile = Rect::from_min_size(left_top, vec2(MARK_SIZE, MARK_SIZE));
    let painter = ui.painter();
    painter.rect_filled(tile, tokens::RADIUS_MENU, tokens::ACCENT_FILL);
    painter.text(
        tile.center(),
        Align2::CENTER_CENTER,
        icons::VIEWPORT,
        theme::icon_font(MARK_ICON_SIZE, true),
        tokens::TEXT_PRIMARY,
    );
    let text_left = tile.right() + tokens::SPACE_12;
    painter.text(
        pos2(text_left, tile.center().y - 1.0),
        Align2::LEFT_BOTTOM,
        EDITOR_NAME,
        FontId::new(NAME_SIZE, theme::semibold()),
        tokens::TEXT_PRIMARY,
    );
    painter.text(
        pos2(text_left, tile.center().y + 2.0),
        Align2::LEFT_TOP,
        format!("Version {}", env!("CARGO_PKG_VERSION")),
        FontId::proportional(theme::SMALL_SIZE),
        tokens::TEXT_SECONDARY,
    );
    tile.bottom()
}

/// An item of the pages: its icon and name, filled while its page is shown. Returns whether
/// it was clicked.
fn page_item(ui: &mut Ui, rect: Rect, glyph: char, name: &str, current: bool) -> bool {
    let response = ui.interact(rect, ui.scope_id().with(name), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Tab, true, current, name));
    let fill = if current {
        Some(tokens::BG_ACTIVE)
    } else if response.hovered() {
        Some(tokens::BG_HOVER)
    } else {
        None
    };
    let painter = ui.painter();
    if let Some(fill) = fill {
        painter.rect_filled(rect, tokens::RADIUS_FIELD, fill);
    }
    let (icon_colour, text_colour) = if current {
        (tokens::ACCENT, tokens::TEXT_PRIMARY)
    } else {
        (tokens::TEXT_SECONDARY, tokens::TEXT_SECONDARY)
    };
    let icon_centre = pos2(
        rect.left() + tokens::SPACE_8 + tokens::ICON_SIZE / 2.0,
        rect.center().y,
    );
    painter.text(
        icon_centre,
        Align2::CENTER_CENTER,
        glyph,
        theme::icon_font(tokens::ICON_SIZE, current),
        icon_colour,
    );
    let font = if current {
        FontId::new(theme::BODY_SIZE, theme::medium())
    } else {
        FontId::proportional(theme::BODY_SIZE)
    };
    painter.text(
        pos2(
            icon_centre.x + tokens::ICON_SIZE / 2.0 + tokens::SPACE_8,
            rect.center().y,
        ),
        Align2::LEFT_CENTER,
        name,
        font,
        text_colour,
    );
    if response.has_focus() {
        let ring = Stroke::new(tokens::FOCUS_RING_WIDTH, tokens::ACCENT);
        painter.rect_stroke(rect, tokens::RADIUS_FIELD, ring, egui::StrokeKind::Inside);
    }
    response.clicked()
}
