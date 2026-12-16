//! A section of the Inspector, one per component (REQ-EDITOR-122): a header bar over the
//! width of the pane with a caret, the icon of the component in its colour, its name, and a
//! menu with Reset, Copy Values, Paste Values and Remove Component. A click on the bar opens
//! and closes the section; a right click opens the menu too. A section of the Environment pane
//! names the entity it shows at the right of its bar, as a link that selects it
//! (REQ-EDITOR-270).

use egui::collapsing_header::CollapsingState;
use egui::{Color32, Sense};

use crate::shell::icons;
use crate::shell::theme::{self, tokens};

/// The height of the header bar of a section.
const HEADER_HEIGHT: f32 = 28.0;
/// The size of the caret that shows whether a section is open.
const CARET_SIZE: f32 = 12.0;
/// The size of the button of the menu of a section.
const MENU_BUTTON: f32 = 22.0;
/// The height of the chip of the entity of a section.
const LINK_HEIGHT: f32 = 18.0;

/// The items of the menu of a section, and which of them can be chosen.
#[derive(Clone, Copy, Default)]
pub(super) struct Menu {
    pub(super) reset: bool,
    pub(super) copy: bool,
    pub(super) paste: bool,
    pub(super) remove: bool,
}

impl Menu {
    /// Whether any item can be chosen: a menu without one has no button.
    fn any(self) -> bool {
        self.reset || self.copy || self.paste || self.remove
    }
}

/// An item chosen from the menu of a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice {
    Reset,
    Copy,
    Paste,
    Remove,
    /// The link to the entity of the section was clicked.
    Select,
}

/// The header of a section: its icon, the colour of the icon, its title and its menu.
pub(super) struct Header<'a> {
    pub(super) icon: char,
    pub(super) colour: Color32,
    pub(super) title: &'a str,
    pub(super) menu: Menu,
    /// The name of the entity that the section shows, as a link at the right of the bar.
    pub(super) link: Option<&'a str>,
}

/// Draws a section with `header`, and `body` under it while it is open. Returns the item
/// chosen from its menu.
pub(super) fn section(
    ui: &mut egui::Ui,
    header: &Header<'_>,
    body: impl FnOnce(&mut egui::Ui),
) -> Option<Choice> {
    let id = ui.make_persistent_id(("section", header.title));
    let mut state = CollapsingState::load_with_default_open(ui.ctx(), id, true);
    let size = egui::vec2(ui.available_width(), HEADER_HEIGHT);
    let (rect, bar) = ui.allocate_exact_size(size, Sense::click());
    let open = state.is_open();
    bar.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::DisclosureTriangle, true, header.title)
    });
    paint_bar(ui, rect, &bar, header, open);
    let mut right = rect.right() - tokens::PANE_MARGIN_X;
    let mut choice = None;
    if header.menu.any() {
        let button = menu_button(ui, rect, header.title);
        right -= MENU_BUTTON + tokens::SPACE_4;
        choice = egui::Popup::menu(&button)
            .show(|ui| items(ui, header.menu))
            .and_then(|shown| shown.inner);
        let context = egui::Popup::context_menu(&bar).show(|ui| items(ui, header.menu));
        choice = choice.or(context.and_then(|shown| shown.inner));
    }
    if let Some(name) = header.link {
        if link(ui, rect, right, (header.title, name)).clicked() {
            choice = Some(Choice::Select);
        }
    }
    if bar.clicked() {
        state.toggle(ui);
    }
    state.store(ui.ctx());
    if state.is_open() {
        egui::Frame::new()
            .inner_margin(egui::Margin {
                left: tokens::PANE_MARGIN_X as i8,
                right: tokens::PANE_MARGIN_X as i8,
                top: tokens::SPACE_4 as i8,
                bottom: tokens::SPACE_8 as i8,
            })
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                // The fields of each section have ids of their own: two components can
                // have fields of one name.
                ui.push_id(("section body", header.title), body);
            });
    }
    choice
}

/// The bar of the header: [`tokens::BG_RAISED`], lighter under the pointer, a line at its
/// top, then the caret, the icon and the title.
fn paint_bar(
    ui: &egui::Ui,
    rect: egui::Rect,
    bar: &egui::Response,
    header: &Header<'_>,
    open: bool,
) {
    let fill = if bar.hovered() {
        tokens::BG_HOVER
    } else {
        tokens::BG_RAISED
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, fill);
    let line = egui::Stroke::new(1.0, tokens::LINE_SUBTLE);
    painter.hline(rect.x_range(), rect.top() + 0.5, line);
    let middle = rect.center().y;
    let caret = if open { icons::COLLAPSE } else { icons::EXPAND };
    let mut x = rect.left() + tokens::PANE_MARGIN_X;
    painter.text(
        egui::pos2(x, middle),
        egui::Align2::LEFT_CENTER,
        caret,
        theme::icon_font(CARET_SIZE, false),
        tokens::TEXT_SECONDARY,
    );
    x += CARET_SIZE + tokens::SPACE_6;
    painter.text(
        egui::pos2(x, middle),
        egui::Align2::LEFT_CENTER,
        header.icon,
        theme::icon_font(tokens::ICON_SIZE, false),
        header.colour,
    );
    x += tokens::ICON_SIZE + tokens::SPACE_8;
    let title = ui.style().text_styles[&theme::section()].clone();
    painter.text(
        egui::pos2(x, middle),
        egui::Align2::LEFT_CENTER,
        header.title,
        title,
        tokens::TEXT_PRIMARY,
    );
}

/// The link to the entity of the section titled `title`: a chip with the entity's name, ending
/// at `right` in the bar, lighter under the pointer, which selects the entity.
fn link(
    ui: &mut egui::Ui,
    bar: egui::Rect,
    right: f32,
    (title, name): (&str, &str),
) -> egui::Response {
    let font = egui::FontId::proportional(theme::SMALL_SIZE);
    let colour = if ui.is_enabled() {
        tokens::TEXT_SECONDARY
    } else {
        tokens::TEXT_DISABLED
    };
    let galley = ui.painter().layout_no_wrap(name.to_owned(), font, colour);
    let size = egui::vec2(galley.size().x + tokens::SPACE_8 * 2.0, LINK_HEIGHT);
    let min = egui::pos2(right - size.x, bar.center().y - size.y / 2.0);
    let rect = egui::Rect::from_min_size(min, size);
    let id = ui.make_persistent_id(("section link", title));
    let response = ui.interact(rect, id, Sense::click());
    let (fill, text) = if response.hovered() && ui.is_enabled() {
        (tokens::BG_ACTIVE, tokens::TEXT_PRIMARY)
    } else {
        (tokens::BG_HOVER, colour)
    };
    ui.painter().rect_filled(rect, LINK_HEIGHT / 2.0, fill);
    let at = rect.center() - galley.size() / 2.0;
    ui.painter().galley(at, galley, text);
    let label = format!("Select {name}");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Link, ui.is_enabled(), &label));
    response.on_hover_text(format!("Select {name} in the Hierarchy"))
}

/// The button of the menu, at the right of the bar, named after the section.
fn menu_button(ui: &mut egui::Ui, bar: egui::Rect, title: &str) -> egui::Response {
    let centre = egui::pos2(
        bar.right() - tokens::PANE_MARGIN_X - MENU_BUTTON / 2.0,
        bar.center().y,
    );
    let rect = egui::Rect::from_center_size(centre, egui::Vec2::splat(MENU_BUTTON));
    let id = ui.make_persistent_id(("section menu", title));
    let response = ui.interact(rect, id, Sense::click());
    if response.hovered()
        || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response))
    {
        ui.painter()
            .rect_filled(rect, tokens::RADIUS_FIELD, tokens::BG_ACTIVE);
    }
    let colour = if ui.is_enabled() {
        tokens::TEXT_SECONDARY
    } else {
        tokens::TEXT_DISABLED
    };
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        icons::MORE,
        theme::icon_font(tokens::ICON_SIZE, false),
        colour,
    );
    let name = format!("{title} menu");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &name));
    response.on_hover_text("Reset, copy, paste or remove")
}

/// The items of the menu. Returns the one chosen.
fn items(ui: &mut egui::Ui, menu: Menu) -> Option<Choice> {
    let mut choice = None;
    let mut item = |ui: &mut egui::Ui, enabled: bool, text: &str, chosen: Choice| {
        if ui.add_enabled(enabled, egui::Button::new(text)).clicked() {
            choice = Some(chosen);
            ui.close();
        }
    };
    item(ui, menu.reset, "Reset", Choice::Reset);
    ui.separator();
    item(ui, menu.copy, "Copy Values", Choice::Copy);
    item(ui, menu.paste, "Paste Values", Choice::Paste);
    ui.separator();
    item(ui, menu.remove, "Remove Component", Choice::Remove);
    choice
}
