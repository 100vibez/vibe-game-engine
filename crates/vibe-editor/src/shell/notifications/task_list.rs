//! The list of every task that runs, over the status bar (REQ-EDITOR-151): for each its
//! name, the time so far and Cancel, its stage and units, a bar over the whole width, and
//! what it works on.

use egui::{vec2, Align, Label, Layout, Margin, RichText, Sense, Ui};

use crate::session::{clock, TaskStatus};

use super::super::icons;
use super::super::task_paint::{percent_text, progress_bar, spinner, units_text, ACCENT};
use super::super::theme::{self, tokens};
use super::tasks::{icon_button, small_mono};
use super::{list_header, NoticeAction};

/// The width of the list, in points.
pub(super) const WIDTH: f32 = 360.0;

/// The size of a spinner of the list, in points.
const SPINNER: f32 = tokens::ICON_SIZE;

/// The frame of the list: a card of the theme's menus.
pub(super) fn frame(ui: &Ui) -> egui::Frame {
    egui::Frame::popup(ui.style())
        .inner_margin(Margin::symmetric(0, tokens::SPACE_8 as i8))
        .corner_radius(tokens::RADIUS_WINDOW)
}

/// Draws the list of `tasks` and gives what was clicked.
pub(super) fn show(ui: &mut Ui, tasks: &[TaskStatus]) -> Option<NoticeAction> {
    ui.set_width(WIDTH);
    ui.spacing_mut().item_spacing.y = 0.0;
    header(ui, tasks.len());
    let mut action = None;
    for task in tasks {
        separator(ui);
        if let Some(clicked) = row(ui, task) {
            action = Some(clicked);
        }
    }
    action
}

/// "Tasks" and how many run.
fn header(ui: &mut Ui, count: usize) {
    let text = RichText::new(format!("{count} running"))
        .small()
        .color(tokens::TEXT_SECONDARY);
    list_header(ui, "Tasks", |ui| ui.add(Label::new(text).selectable(false)));
    ui.add_space(tokens::SPACE_6);
}

/// A line between rows over the whole width.
fn separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), Sense::hover());
    ui.painter().hline(
        rect.x_range(),
        rect.center().y,
        egui::Stroke::new(1.0, tokens::LINE_SUBTLE),
    );
}

/// The inner margin of the rows.
fn padded(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .inner_margin(Margin::symmetric(tokens::SPACE_12 as i8, 0))
        .show(ui, add);
}

/// One task. Gives `Cancel` when its button was clicked.
fn row(ui: &mut Ui, task: &TaskStatus) -> Option<NoticeAction> {
    let mut cancelled = false;
    padded(ui, |ui| {
        ui.add_space(tokens::SPACE_8);
        cancelled = ui.horizontal(|ui| name_row(ui, task)).inner;
        indented(ui, |ui| body(ui, task));
        ui.add_space(tokens::SPACE_8);
    });
    cancelled.then_some(NoticeAction::Cancel(task.id))
}

/// The spinner and the name at the left, the time and Cancel at the right. Gives whether
/// Cancel was clicked.
fn name_row(ui: &mut Ui, task: &TaskStatus) -> bool {
    ui.spacing_mut().item_spacing.x = tokens::SPACE_8;
    let (rect, _) = ui.allocate_exact_size(vec2(SPINNER, SPINNER), Sense::hover());
    spinner(ui, rect, ACCENT);
    let name = RichText::new(&task.name).text_style(theme::section());
    ui.add(Label::new(name).selectable(false));
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        let name = format!("Cancel {}", task.name);
        let cancelled = task.cancellable && icon_button(ui, icons::CLOSE, 20.0, &name).clicked();
        let time = RichText::new(clock(task.elapsed)).font(small_mono());
        ui.add(Label::new(time.color(tokens::TEXT_SECONDARY)).selectable(false))
            .on_hover_text("Time since it started");
        cancelled
    })
    .inner
}

/// The lines under the name, in line with it.
fn indented(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(SPINNER + tokens::SPACE_8 - ui.spacing().item_spacing.x);
        ui.vertical(add);
    });
}

/// The stage and the units, the bar, and what the stage works on.
fn body(ui: &mut Ui, task: &TaskStatus) {
    ui.spacing_mut().item_spacing.y = tokens::SPACE_4;
    ui.horizontal(|ui| {
        let stage = RichText::new(&task.stage)
            .small()
            .color(tokens::TEXT_PRIMARY);
        ui.add(Label::new(stage).selectable(false).truncate());
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            // The share of the task, which for an import is that of its bytes.
            let part = task.fraction().unwrap_or(0.0);
            let counts = match task.units {
                Some(units) => format!("{}  ·  {}", units_text(units), percent_text(part)),
                None => "Counting".to_owned(),
            };
            let counts = RichText::new(counts).font(small_mono());
            ui.add(Label::new(counts.color(tokens::TEXT_SECONDARY)).selectable(false));
        });
    });
    let (bar, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), tokens::SPACE_4), Sense::hover());
    progress_bar(ui, bar, task.fraction());
    if let Some(detail) = &task.detail {
        let detail = RichText::new(detail).small().color(tokens::TEXT_SECONDARY);
        ui.add(Label::new(detail).selectable(false).truncate());
    }
}
