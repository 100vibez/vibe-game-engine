//! The widgets of the controls that float over the picture of the viewport (REQ-EDITOR-140):
//! rounded groups, square icon buttons, pills with a menu and icons with a menu.

use egui::{Color32, Response, Role, Sense, Ui, WidgetInfo};

use crate::shell::icons;
use crate::shell::theme::tokens::{
    ACCENT_FILL, BG_ACTIVE, BG_RAISED, ICON_SIZE, LINE_SUBTLE, RADIUS_FIELD, RADIUS_MENU,
    TEXT_DISABLED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use crate::shell::theme::{icon_font, BODY_SIZE};

/// The side of a button, in points.
pub(super) const BUTTON: f32 = 26.0;
/// The padding of a group around its buttons.
const GROUP_PADDING: i8 = 2;
/// The width of the border of a group.
const GROUP_BORDER: f32 = 1.0;
/// The height of a group: a button, its padding and the border.
pub(super) const GROUP_HEIGHT: f32 = BUTTON + 2.0 * (GROUP_PADDING as f32 + GROUP_BORDER);
/// How opaque the groups are over the picture.
const GROUP_OPACITY: f32 = 0.92;
/// How much lighter than `bg.active` a pressed control is.
const PRESSED_LIGHTEN: f32 = 0.3;
/// The size of the caret of a pill.
const CARET_SIZE: f32 = 10.0;
/// The size of the caret of a button of an icon that opens a menu.
const SMALL_CARET_SIZE: f32 = 8.0;
/// How much wider than a square button such a button is, for its caret.
const MENU_CARET_ROOM: f32 = 6.0;

/// The fill of a group over the picture: `bg.raised` at 92%.
pub(super) fn group_fill() -> Color32 {
    BG_RAISED.gamma_multiply(GROUP_OPACITY)
}

/// A rounded group of controls in a row, over the picture.
pub(super) fn group<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    egui::Frame::new()
        .fill(group_fill())
        .corner_radius(RADIUS_MENU)
        .stroke((GROUP_BORDER, LINE_SUBTLE))
        .inner_margin(GROUP_PADDING)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            ui.horizontal(add).inner
        })
}

/// What a button says about itself: its name for assistive technology and its tooltip.
#[derive(Clone, Copy)]
pub(super) struct Named<'a> {
    pub name: &'a str,
    pub tooltip: &'a str,
}

/// The fill of a control in its state. Over a group of `bg.raised`, `bg.hover` could hardly
/// be told from the group, so hover is `bg.active` and pressed a step lighter.
fn fill(response: &Response, on: bool) -> Color32 {
    if on {
        ACCENT_FILL
    } else if response.is_pointer_button_down_on() {
        BG_ACTIVE.lerp_to_gamma(TEXT_DISABLED, PRESSED_LIGHTEN)
    } else if response.hovered() {
        BG_ACTIVE
    } else {
        Color32::TRANSPARENT
    }
}

/// A square button with an icon. `on` fills it with the accent and the icon with its fill
/// weight; `toggled`, when there is one, is the state it reports to assistive technology.
pub(super) fn icon_button(
    ui: &mut Ui,
    icon: char,
    on: bool,
    toggled: Option<bool>,
    named: Named<'_>,
) -> Response {
    let sense = if ui.is_enabled() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(BUTTON), sense);
    let enabled = ui.is_enabled();
    response.widget_info(|| match toggled {
        Some(toggled) => WidgetInfo::selected(Role::Button, enabled, toggled, named.name),
        None => WidgetInfo::labeled(Role::Button, enabled, named.name),
    });
    let colour = if enabled { TEXT_PRIMARY } else { TEXT_DISABLED };
    let painter = ui.painter();
    painter.rect_filled(rect, RADIUS_FIELD, fill(&response, on && enabled));
    let font = icon_font(ICON_SIZE, on);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icon,
        font,
        colour,
    );
    response.on_hover_text(named.tooltip)
}

/// A button with an optional icon, a label and a caret, which opens a menu. `framed` gives
/// it a group of its own.
pub(super) fn pill(
    ui: &mut Ui,
    icon: Option<char>,
    label: &str,
    framed: bool,
    named: Named<'_>,
) -> Response {
    pill_in(ui, (icon, label, TEXT_PRIMARY), framed, named)
}

/// A pill whose label has the colour `colour`: `text.secondary` for a choice that does not act
/// now, such as the step of snapping while snapping is off.
pub(super) fn pill_in(
    ui: &mut Ui,
    (icon, label, colour): (Option<char>, &str, Color32),
    framed: bool,
    named: Named<'_>,
) -> Response {
    let font = egui::FontId::proportional(BODY_SIZE);
    let text = ui.painter().layout_no_wrap(label.into(), font, colour);
    let icon_width = icon.map_or(0.0, |_| ICON_SIZE + 6.0);
    let width = 8.0 + icon_width + text.size().x + 6.0 + CARET_SIZE + 8.0;
    let height = if framed { GROUP_HEIGHT } else { BUTTON };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(width, height), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, named.name));
    let painter = ui.painter();
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let state_fill = fill(&response, false);
    if framed {
        painter.rect(
            rect,
            RADIUS_MENU,
            group_fill(),
            (GROUP_BORDER, LINE_SUBTLE),
            egui::StrokeKind::Inside,
        );
    }
    let inner = if framed {
        rect.shrink(f32::from(GROUP_PADDING) + GROUP_BORDER)
    } else {
        rect
    };
    let state_fill = if open { BG_ACTIVE } else { state_fill };
    painter.rect_filled(inner, RADIUS_FIELD, state_fill);
    let mut x = rect.left() + 8.0;
    if let Some(icon) = icon {
        let at = egui::pos2(x, rect.center().y);
        let font = icon_font(ICON_SIZE, false);
        painter.text(at, egui::Align2::LEFT_CENTER, icon, font, TEXT_SECONDARY);
        x += icon_width;
    }
    let top = rect.center().y - text.size().y / 2.0;
    painter.galley(egui::pos2(x, top), text, colour);
    let caret = egui::pos2(rect.right() - 8.0, rect.center().y);
    let font = icon_font(CARET_SIZE, false);
    painter.text(
        caret,
        egui::Align2::RIGHT_CENTER,
        icons::COLLAPSE,
        font,
        TEXT_SECONDARY,
    );
    response.on_hover_text(named.tooltip)
}

/// A button of an icon and a small caret, in a group, which opens a menu. It is a few points
/// wider than a square button, so that the right side of the controls stays in one row in a
/// window of 1280 points. The icon has the colour `colour`: `text.secondary` when what the
/// menu chooses shows nothing.
pub(super) fn icon_menu_button(
    ui: &mut Ui,
    (icon, colour): (char, Color32),
    named: Named<'_>,
) -> Response {
    let size = egui::vec2(BUTTON + MENU_CARET_ROOM, BUTTON);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::ComboBox, true, named.name));
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    let state_fill = if open {
        BG_ACTIVE
    } else {
        fill(&response, false)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, RADIUS_FIELD, state_fill);
    let at = egui::pos2(rect.left() + 4.0, rect.center().y);
    let font = icon_font(ICON_SIZE, false);
    painter.text(at, egui::Align2::LEFT_CENTER, icon, font, colour);
    let caret = egui::pos2(rect.right() - 3.0, rect.center().y);
    let font = icon_font(SMALL_CARET_SIZE, false);
    painter.text(
        caret,
        egui::Align2::RIGHT_CENTER,
        icons::COLLAPSE,
        font,
        TEXT_SECONDARY,
    );
    response.on_hover_text(named.tooltip)
}
