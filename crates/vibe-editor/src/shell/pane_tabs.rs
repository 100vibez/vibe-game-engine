//! The tabs of the docked panes (REQ-EDITOR-094): the pane's icon and its name, on a tab strip
//! of the theme.

use egui::{Align2, CornerRadius, Id, Rect, Response, Role, Sense, Ui, WidgetInfo};
use egui_tiles::TabState;

use super::icons;
use super::layout::Pane;
use super::theme::{self, tokens};

/// The space at the left and the right of a tab's content, in points.
const PADDING: f32 = tokens::SPACE_12;
/// The space between a tab's icon and its name, in points.
const ICON_GAP: f32 = tokens::SPACE_6;
/// The space above a tab, in which the strip shows, in points.
const TOP_GAP: f32 = tokens::SPACE_4;

/// The icon of `pane`.
pub(super) fn icon(pane: Pane) -> char {
    match pane {
        Pane::Hierarchy => icons::HIERARCHY,
        Pane::Viewport => icons::VIEWPORT,
        Pane::Inspector => icons::INSPECTOR,
        Pane::Environment => icons::ENVIRONMENT,
        Pane::Assets => icons::ASSETS,
        Pane::Console => icons::CONSOLE,
    }
}

/// What a tab shows: an icon, which a tab of a group of panes has not, and a name.
pub(super) struct TabContent<'a> {
    pub icon: Option<char>,
    pub name: &'a str,
}

/// Draws a tab with `content` and gives its response, which can be clicked and, when
/// `draggable`, dragged.
pub(super) fn show(
    ui: &mut Ui,
    id: Id,
    content: &TabContent<'_>,
    state: &TabState,
    draggable: bool,
) -> Response {
    let name_font = egui::TextStyle::Button.resolve(ui.style());
    let name =
        ui.painter()
            .layout_no_wrap(content.name.to_owned(), name_font, tokens::TEXT_PRIMARY);
    let icon_width = content.icon.map_or(0.0, |_| tokens::ICON_SIZE + ICON_GAP);
    let width = 2.0 * PADDING + icon_width + name.size().x;
    let (_, rect) = ui.allocate_space(egui::vec2(width, ui.available_height()));
    let sense = if draggable {
        Sense::click_and_drag()
    } else {
        Sense::click()
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| {
        WidgetInfo::selected(Role::Button, ui.is_enabled(), state.active, content.name)
    });
    if state.is_being_dragged || !ui.is_rect_visible(rect) {
        return response;
    }
    let colour = text_colour(state, response.hovered());
    let tab = rect.with_min_y(rect.top() + TOP_GAP);
    paint_background(ui, tab, state, response.hovered());
    let mut x = tab.left() + PADDING;
    if let Some(glyph) = content.icon {
        ui.painter().text(
            egui::pos2(x, tab.center().y),
            Align2::LEFT_CENTER,
            glyph,
            theme::icon_font(tokens::ICON_SIZE, false),
            colour,
        );
        x += icon_width;
    }
    let top = tab.center().y - name.size().y / 2.0;
    ui.painter().galley(egui::pos2(x, top), name, colour);
    response
}

/// The active tab joins its pane: [`tokens::BG_PANEL`], with rounded top corners. Another tab
/// has no fill, and [`tokens::BG_HOVER`] under the pointer.
fn paint_background(ui: &Ui, tab: Rect, state: &TabState, hovered: bool) {
    let fill = if state.active {
        tokens::BG_PANEL
    } else if hovered {
        tokens::BG_HOVER
    } else {
        return;
    };
    let radius = CornerRadius {
        nw: tokens::RADIUS_MENU,
        ne: tokens::RADIUS_MENU,
        sw: 0,
        se: 0,
    };
    ui.painter().rect_filled(tab, radius, fill);
}

fn text_colour(state: &TabState, hovered: bool) -> egui::Color32 {
    if state.active || hovered {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    }
}
