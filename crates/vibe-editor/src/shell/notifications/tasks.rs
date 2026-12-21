//! The long work in the status bar (REQ-EDITOR-150, REQ-EDITOR-151): the first task with a
//! spinner, its stage, its units, a bar, the time so far and Cancel; the number of the
//! others; and a click that lists them all.

use egui::{vec2, Align2, Id, Label, PopupCloseBehavior, RectAlign, Response, RichText, Sense, Ui};

use crate::session::{clock, TaskStatus};

use super::super::icons;
use super::super::task_paint::{progress_bar, spinner, units_text, ACCENT};
use super::super::theme::{self, tokens};
use super::{task_list, NoticeAction};

/// The width of the bar of the status bar, in points (`docs/editor/design.md`).
const BAR_WIDTH: f32 = 140.0;

/// The widest that what the first task works on is shown in the status bar, in points; a
/// longer text is cut with "…" (REQ-EDITOR-284).
const DETAIL_WIDTH: f32 = 220.0;

/// The size of the Cancel button, in points.
const CANCEL_SIZE: f32 = 18.0;

/// The id of the list of tasks.
const LIST_ID: &str = "task_list";

/// Draws the tasks that run into the status bar, laid out from the right: the number of
/// the tasks when there are several, Cancel of the first, then the first. A click on the
/// first or on the number lists them all; `open_list` opens the list as a click would.
/// Gives what was clicked.
pub(in crate::shell) fn tasks(
    ui: &mut Ui,
    tasks: &[TaskStatus],
    open_list: bool,
) -> Option<NoticeAction> {
    let first = tasks.first()?;
    let chip = (tasks.len() > 1).then(|| count_chip(ui, tasks.len()));
    let mut action = None;
    if first.cancellable && cancel_button(ui, first) {
        action = Some(NoticeAction::Cancel(first.id));
    }
    let summary = summary(ui, first, tasks.len());
    let chip_clicked = chip.as_ref().is_some_and(Response::clicked);
    let command = if open_list || chip_clicked {
        Some(egui::SetOpenCommand::Bool(true))
    } else {
        summary.clicked().then_some(egui::SetOpenCommand::Toggle)
    };
    let anchor = chip.map_or(summary.rect, |chip| summary.rect.union(chip.rect));
    let popup = egui::Popup::new(Id::unique(LIST_ID), ui.ctx().clone(), anchor, ui.layer_id())
        .anchor_widget(summary.id)
        .align(RectAlign::TOP_END)
        .align_alternatives(&[])
        .gap(tokens::SPACE_6)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .open_memory(command)
        .frame(task_list::frame(ui))
        .width(task_list::WIDTH);
    let listed = popup.show(|ui| task_list::show(ui, tasks));
    listed.and_then(|shown| shown.inner).or(action)
}

/// The first task as one button, laid out from the right: the time, the bar, the units,
/// what it works on, the stage and the spinner.
fn summary(ui: &mut Ui, first: &TaskStatus, count: usize) -> Response {
    let back = ui.painter().add(egui::Shape::Noop);
    let shown = ui.scope(|ui| {
        ui.spacing_mut().item_spacing.x = tokens::SPACE_6;
        let time = RichText::new(clock(first.elapsed)).font(small_mono());
        ui.add(Label::new(time.color(tokens::TEXT_SECONDARY)).selectable(false));
        let (bar, _) = ui.allocate_exact_size(vec2(BAR_WIDTH, tokens::SPACE_4), Sense::hover());
        progress_bar(ui, bar, first.fraction());
        if let Some(units) = first.units {
            let units = RichText::new(units_text(units)).font(small_mono());
            ui.add(Label::new(units.color(tokens::TEXT_SECONDARY)).selectable(false));
        }
        let stage = RichText::new(&first.stage)
            .small()
            .color(tokens::TEXT_PRIMARY);
        let size = tokens::ICON_SIZE_SMALL - 1.0;
        if let Some(detail) = first.detail.as_deref().filter(|detail| !detail.is_empty()) {
            let stage_width = text_width(ui, &first.stage);
            let spacing = ui.spacing().item_spacing.x;
            let room = ui.available_width() - stage_width - size - 2.0 * spacing;
            detail_label(ui, detail, room.min(DETAIL_WIDTH));
        }
        ui.add(Label::new(stage).selectable(false));
        let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
        spinner(ui, rect, ACCENT);
    });
    let response = shown.response.interact(Sense::click());
    if response.hovered() {
        let rect = response
            .rect
            .expand2(vec2(tokens::SPACE_4, tokens::SPACE_2));
        let shape = egui::Shape::rect_filled(rect, tokens::RADIUS_FIELD, tokens::BG_HOVER);
        ui.painter().set(back, shape);
    }
    let working = first.detail.as_deref().filter(|detail| !detail.is_empty());
    let tip = match (count, working) {
        (1, None) => format!("{}: {}. Click for more", first.name, first.stage),
        (1, Some(detail)) => format!("{}: {}, {detail}. Click for more", first.name, first.stage),
        (_, None) => format!("{count} tasks run. Click to see them all"),
        (_, Some(detail)) => {
            format!("{count} tasks run; the first works on {detail}. Click to see them all")
        }
    };
    response.on_hover_text(tip)
}

/// What the first task works on, in secondary text, at most `room` points wide: cut with
/// "…" when longer. The tooltip of the summary gives it whole.
fn detail_label(ui: &mut Ui, detail: &str, room: f32) {
    if room < MIN_DETAIL_WIDTH {
        return;
    }
    // A point more than the text, so that a text that fits is never cut by a rounding.
    let width = (text_width(ui, detail) + 1.0).min(room);
    let text = RichText::new(detail).small().color(tokens::TEXT_SECONDARY);
    let label = Label::new(text).selectable(false).truncate();
    ui.add_sized(vec2(width, ui.spacing().interact_size.y), label);
}

/// The narrowest room in which what the first task works on is shown at all, in points.
const MIN_DETAIL_WIDTH: f32 = 24.0;

/// The width of `text` in Small text, in points.
fn text_width(ui: &Ui, text: &str) -> f32 {
    let font = egui::FontId::proportional(theme::SMALL_SIZE);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, tokens::TEXT_SECONDARY);
    galley.size().x
}

/// The number of the tasks, in a small pill: "2 tasks". A click lists them.
fn count_chip(ui: &mut Ui, count: usize) -> Response {
    let text = format!("{count} tasks");
    let font = egui::FontId::new(theme::SMALL_SIZE, theme::medium());
    let galley = ui
        .painter()
        .layout_no_wrap(text.clone(), font, tokens::TEXT_PRIMARY);
    let size = vec2(galley.size().x + 2.0 * tokens::SPACE_6, 16.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let fill = if response.hovered() {
        tokens::LINE_STRONG
    } else {
        tokens::BG_ACTIVE
    };
    painter.rect_filled(rect, tokens::RADIUS_FIELD, fill);
    let pos = rect.center() - galley.size() * 0.5;
    painter.galley(pos, galley, tokens::TEXT_PRIMARY);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &text));
    response.on_hover_text("Show every task that runs")
}

/// The button that cancels `task`. Gives whether it was clicked.
fn cancel_button(ui: &mut Ui, task: &TaskStatus) -> bool {
    let name = format!("Cancel {}", task.name);
    icon_button(ui, icons::CLOSE, CANCEL_SIZE, &name).clicked()
}

/// A small square button of `size` points with `glyph`, named `name` for the tooltip and the
/// accessibility tree.
pub(super) fn icon_button(ui: &mut Ui, glyph: char, size: f32, name: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(size, size), Sense::click());
    let fill = if response.is_pointer_button_down_on() {
        Some(tokens::BG_ACTIVE)
    } else if response.hovered() {
        Some(tokens::BG_HOVER)
    } else {
        None
    };
    if let Some(fill) = fill {
        ui.painter().rect_filled(rect, tokens::RADIUS_FIELD, fill);
    }
    let colour = if response.hovered() {
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    let font = theme::icon_font((size * 0.67).round(), false);
    let centre = rect.center();
    ui.painter()
        .text(centre, Align2::CENTER_CENTER, glyph, font, colour);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    response.on_hover_text(name)
}

/// Monospace text at the size of small text: times and counts.
pub(super) fn small_mono() -> egui::FontId {
    egui::FontId::monospace(theme::SMALL_SIZE)
}
