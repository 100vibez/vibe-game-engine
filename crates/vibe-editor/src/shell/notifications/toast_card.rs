//! One toast (REQ-EDITOR-152): a card of 300 points in `bg.raised` with a border of
//! `line.strong`, the icon of its state, its title, the first error of a failure in a box,
//! a line of at most two rows that may end with a link, and a close button.

use egui::{vec2, Align, FontSelection, Label, Layout, Margin, Rect, RichText, Sense, Stroke, Ui};

use crate::cargo_output::FirstError;
use crate::session::{PostedToast, Toast};

use super::super::icons;
use super::super::task_paint::{level_mark, FAILURE};
use super::super::theme::{self, tokens};
use super::tasks::{icon_button, small_mono};
use super::NoticeAction;

/// The width of a toast, in points (`docs/editor/design.md`).
pub(super) const WIDTH: f32 = 300.0;

/// The inner margin of a toast, left and right.
const MARGIN_X: f32 = tokens::SPACE_12;

/// The inner margin of a toast, top and bottom.
const MARGIN_Y: f32 = tokens::SPACE_8 + tokens::SPACE_2;

/// The size of the icon of the state.
const MARK: f32 = tokens::ICON_SIZE;

/// The space between the icon and the title.
const MARK_GAP: f32 = tokens::SPACE_8;

/// The size of the close button.
const CLOSE: f32 = 20.0;

/// The most rows that the line of a toast takes before it is cut (REQ-EDITOR-193).
const LINE_ROWS: usize = 2;

/// The frame of a toast.
pub(super) fn frame() -> egui::Frame {
    egui::Frame::new()
        .fill(tokens::BG_RAISED)
        .stroke(Stroke::new(1.0, tokens::LINE_STRONG))
        .corner_radius(tokens::RADIUS_WINDOW)
        .shadow(tokens::SHADOW)
        .inner_margin(Margin::symmetric(MARGIN_X as i8, MARGIN_Y as i8))
}

/// Draws `posted` in its frame and gives what was clicked, and the rectangle of the card.
pub(super) fn card(ui: &mut Ui, posted: &PostedToast) -> (Option<NoticeAction>, Rect) {
    let shown = frame().show(ui, |ui| {
        ui.set_width(WIDTH - 2.0 * MARGIN_X);
        ui.spacing_mut().item_spacing.y = tokens::SPACE_4;
        content(ui, posted)
    });
    (shown.inner, shown.response.rect)
}

/// The rows of the card.
fn content(ui: &mut Ui, posted: &PostedToast) -> Option<NoticeAction> {
    let toast = &posted.toast;
    let mut action = title_row(ui, toast).then_some(NoticeAction::Close(posted.id));
    indented(ui, |ui| {
        if let Some(error) = &toast.error {
            error_box(ui, error);
        }
        if let Some(clicked) = line_row(ui, toast) {
            action = Some(clicked);
        }
    });
    action
}

/// The icon of the state, the title and the close button. Gives whether it was closed.
fn title_row(ui: &mut Ui, toast: &Toast) -> bool {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let (rect, _) = ui.allocate_exact_size(vec2(MARK, MARK), Sense::hover());
        level_mark(ui, rect, toast.level);
        ui.add_space(MARK_GAP);
        let right = Layout::right_to_left(Align::Center);
        ui.with_layout(right, |ui| {
            let name = format!("Close {}", toast.title);
            let closed = icon_button(ui, icons::CLOSE, CLOSE, &name).clicked();
            ui.add_space(tokens::SPACE_4);
            let left = Layout::left_to_right(Align::Center);
            ui.with_layout(left, |ui| {
                let title = RichText::new(&toast.title).text_style(theme::section());
                ui.add(Label::new(title).selectable(false).truncate());
            });
            closed
        })
        .inner
    })
    .inner
}

/// The rows under the title, in line with it.
fn indented(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(MARK + MARK_GAP - ui.spacing().item_spacing.x);
        ui.vertical(add);
    });
}

/// The line, and its link: at the right of the line when both fit, or else under it.
/// Gives `Follow` when the link was clicked.
fn line_row(ui: &mut Ui, toast: &Toast) -> Option<NoticeAction> {
    let Some(link) = &toast.link else {
        line(ui, &toast.line);
        return None;
    };
    let words = RichText::new(link.label()).small().color(tokens::ACCENT);
    let together = text_width(ui, &toast.line) + tokens::SPACE_12 + text_width(ui, link.label())
        <= ui.available_width();
    let mut clicked = false;
    if together {
        ui.horizontal(|ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                clicked = ui.add(egui::Link::new(words)).clicked();
                line(ui, &toast.line);
            });
        });
    } else {
        line(ui, &toast.line);
        clicked = ui.add(egui::Link::new(words)).clicked();
    }
    clicked.then(|| NoticeAction::Follow(link.clone()))
}

/// The width of `text` in Small text, in points.
fn text_width(ui: &Ui, text: &str) -> f32 {
    let font = egui::FontId::proportional(theme::SMALL_SIZE);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, tokens::TEXT_SECONDARY);
    galley.size().x
}

/// The line of a toast in Small text, over at most [`LINE_ROWS`] rows and cut with an
/// ellipsis after them (REQ-EDITOR-193); the whole line is in its tooltip.
fn line(ui: &mut Ui, text: &str) {
    if text.is_empty() {
        return;
    }
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        let words = RichText::new(text).small().color(tokens::TEXT_SECONDARY);
        let words = egui::WidgetText::from(words);
        let job = words.into_layout_job(ui.style(), FontSelection::Default, Align::Min);
        let mut job = std::sync::Arc::unwrap_or_clone(job);
        job.wrap.max_rows = LINE_ROWS;
        job.wrap.overflow_character = Some('…');
        let label = ui.add(Label::new(job).selectable(false).wrap());
        label.on_hover_text(text);
    });
}

/// The first error of a failure and its place, in a box (REQ-EDITOR-087).
fn error_box(ui: &mut Ui, error: &FirstError) {
    let frame = egui::Frame::new()
        .fill(tokens::BG_INPUT)
        .corner_radius(tokens::RADIUS_FIELD)
        .inner_margin(Margin::symmetric(
            tokens::SPACE_8 as i8,
            tokens::SPACE_6 as i8,
        ));
    frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.spacing_mut().item_spacing.y = tokens::SPACE_2;
        let message = RichText::new(&error.message).font(small_mono());
        ui.add(Label::new(message.color(FAILURE)).wrap());
        if let Some(location) = &error.location {
            let location = RichText::new(location).font(small_mono());
            ui.add(Label::new(location.color(tokens::TEXT_SECONDARY)));
        }
    });
}
