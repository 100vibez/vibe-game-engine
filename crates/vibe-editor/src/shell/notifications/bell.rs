//! The bell at the right end of the status bar (REQ-EDITOR-154): a dot in the colour of a
//! warning or an error that was not seen, and a click that lists the toasts of the session,
//! the newest first.

use std::time::Instant;

use egui::{
    vec2, Align, Align2, Id, Label, Layout, Margin, PopupCloseBehavior, Rect, RectAlign, Response,
    RichText, Sense, Ui,
};

use crate::session::{EditorSession, PostedToast};

use super::super::icons;
use super::super::task_paint::{level_colour, level_mark};
use super::super::theme::{self, tokens};
use super::{ago, list_header, NoticeAction};

/// The size of the bell's button, in points.
const BUTTON: f32 = 22.0;

/// The width of the list, in points.
const WIDTH: f32 = 340.0;

/// The tallest the list grows before it scrolls, in points.
const MAX_HEIGHT: f32 = 360.0;

/// The most toasts that the list shows without a scroll bar.
const ROWS_WITHOUT_SCROLLING: usize = 5;

/// The size of the icon of the state of a row.
const MARK: f32 = tokens::ICON_SIZE_SMALL;

/// Draws the bell and, when it was clicked, the list of the toasts. Gives what was clicked.
pub(in crate::shell) fn bell(ui: &mut Ui, session: &EditorSession) -> Option<NoticeAction> {
    let (rect, response) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), Sense::click());
    let id = Id::unique("notifications_list");
    let open = egui::Popup::is_id_open(ui.ctx(), id);
    paint_bell(ui, rect, &response, open, session);
    let name = match session.toasts().len() {
        0 => "Notifications".to_owned(),
        count => format!("Notifications ({count})"),
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
    let response = response.on_hover_text("Notifications of this session");
    let mut action = response.clicked().then_some(NoticeAction::Seen);
    let popup = egui::Popup::new(id, ui.ctx().clone(), &response, ui.layer_id())
        .anchor_widget(response.id)
        .align(RectAlign::TOP_END)
        .align_alternatives(&[])
        .gap(tokens::SPACE_6)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .open_memory(response.clicked().then_some(egui::SetOpenCommand::Toggle))
        .frame(
            egui::Frame::popup(ui.style())
                .inner_margin(Margin::symmetric(0, tokens::SPACE_8 as i8))
                .corner_radius(tokens::RADIUS_WINDOW),
        )
        .width(WIDTH);
    if let Some(shown) = popup.show(|ui| list(ui, session)) {
        action = shown.inner.or(action);
    }
    action
}

/// The bell in its states, and the dot of a warning or an error not yet seen.
fn paint_bell(ui: &Ui, rect: Rect, response: &Response, open: bool, session: &EditorSession) {
    let fill = if open || response.is_pointer_button_down_on() {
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
    let colour = if response.hovered() || open {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    let font = theme::icon_font(tokens::ICON_SIZE_SMALL, false);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icons::NOTIFICATIONS,
        font,
        colour,
    );
    if let Some(level) = session.unseen_level() {
        let centre = rect.center() + vec2(4.5, -4.5);
        painter.circle_filled(centre, 4.0, tokens::BG_BASE);
        painter.circle_filled(centre, 3.0, level_colour(level));
    }
}

/// The list of the toasts of the session, with its header. Gives what was clicked.
fn list(ui: &mut Ui, session: &EditorSession) -> Option<NoticeAction> {
    ui.set_width(WIDTH);
    ui.spacing_mut().item_spacing.y = 0.0;
    let mut action = header(ui, !session.toasts().is_empty());
    if session.toasts().is_empty() {
        empty(ui);
        return action;
    }
    let now = Instant::now();
    let mut rows = |ui: &mut Ui| {
        for posted in session.toasts().iter().rev() {
            if let Some(clicked) = row(ui, posted, now) {
                action = Some(clicked);
            }
        }
    };
    if session.toasts().len() <= ROWS_WITHOUT_SCROLLING {
        rows(ui);
    } else {
        egui::ScrollArea::vertical()
            .max_height(MAX_HEIGHT)
            .min_scrolled_height(MAX_HEIGHT)
            .show(ui, rows);
    }
    action
}

/// "Notifications", and Clear when there is something to clear.
fn header(ui: &mut Ui, any: bool) -> Option<NoticeAction> {
    let clear = list_header(ui, "Notifications", |ui| {
        let clear = egui::Button::new(RichText::new("Clear").small()).frame(false);
        ui.add_enabled(any, clear)
            .on_hover_text("Forget these notifications")
            .clicked()
    });
    ui.add_space(tokens::SPACE_6);
    clear.then_some(NoticeAction::Clear)
}

/// The rows' inner margin.
fn padded(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .inner_margin(Margin::symmetric(tokens::SPACE_12 as i8, 0))
        .show(ui, add);
}

/// What the list says when the session has no toasts.
fn empty(ui: &mut Ui) {
    padded(ui, |ui| {
        ui.add_space(tokens::SPACE_12);
        ui.vertical_centered(|ui| {
            let text = RichText::new("No notifications yet").color(tokens::TEXT_SECONDARY);
            ui.add(Label::new(text).selectable(false));
            let hint = "How Play, Build and other work ended is listed here";
            let hint = RichText::new(hint).small().color(tokens::TEXT_SECONDARY);
            ui.add(Label::new(hint).selectable(false));
        });
        ui.add_space(tokens::SPACE_12);
    });
}

/// One toast: the icon of its state, its title and line, and when it was posted. A click on
/// a toast with a link follows it.
fn row(ui: &mut Ui, posted: &PostedToast, now: Instant) -> Option<NoticeAction> {
    let separator = ui.allocate_exact_size(vec2(WIDTH, 1.0), Sense::hover()).0;
    ui.painter().hline(
        separator.x_range(),
        separator.center().y,
        egui::Stroke::new(1.0, tokens::LINE_SUBTLE),
    );
    let back = ui.painter().add(egui::Shape::Noop);
    let shown = egui::Frame::new()
        .inner_margin(Margin::symmetric(
            tokens::SPACE_12 as i8,
            tokens::SPACE_8 as i8,
        ))
        .show(ui, |ui| row_content(ui, posted, now));
    let link = posted.toast.link.as_ref();
    let sense = if link.is_some() {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = shown.response.interact(sense);
    if link.is_some() && response.hovered() {
        let fill = egui::Shape::rect_filled(response.rect, 0.0, tokens::BG_HOVER);
        ui.painter().set(back, fill);
    }
    let link = link?;
    let response = response.on_hover_text(link.label());
    response
        .clicked()
        .then(|| NoticeAction::Follow(link.clone()))
}

/// The icon, the title with the time at the right, and the line under the title.
fn row_content(ui: &mut Ui, posted: &PostedToast, now: Instant) {
    ui.set_width(WIDTH - 2.0 * tokens::SPACE_12);
    ui.spacing_mut().item_spacing = vec2(tokens::SPACE_8, tokens::SPACE_2);
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(MARK, MARK), Sense::hover());
        level_mark(ui, rect, posted.toast.level);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let time = RichText::new(ago(posted.posted, now)).small();
            ui.add(Label::new(time.color(tokens::TEXT_SECONDARY)).selectable(false));
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                let title = RichText::new(&posted.toast.title)
                    .font(egui::FontId::new(theme::BODY_SIZE, theme::medium()));
                ui.add(Label::new(title).selectable(false).truncate());
            });
        });
    });
    if posted.toast.line.is_empty() {
        return;
    }
    ui.horizontal(|ui| {
        ui.add_space(MARK + tokens::SPACE_8 - ui.spacing().item_spacing.x);
        let line = RichText::new(&posted.toast.line)
            .small()
            .color(tokens::TEXT_SECONDARY);
        ui.add(Label::new(line).selectable(false).truncate());
    });
}
