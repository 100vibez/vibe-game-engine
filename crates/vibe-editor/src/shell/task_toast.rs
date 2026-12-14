//! The notification of a task (REQ-EDITOR-084 to REQ-EDITOR-087): a card at the bottom
//! right of the Viewport, where the user looks after Play, that says what Play, Build, Run
//! Build or Write Component Types does now, how far it is, for how long, with Cancel; and
//! then how it ended. It does not block the editor. The status bar says the same in a line
//! (`status.rs`), and shows the card again when it was hidden.

use std::time::Duration;

use egui::{
    vec2, Align, Align2, Color32, Id, Layout, Margin, Order, Pos2, Rect, RichText, Sense, Ui,
};

use crate::session::{Outcome, Progress, Task, TaskEnd};

use super::task_paint::{
    clock, cross_mark, detail_text, percent_text, progress_bar, purpose_text, spinner,
    square_at_left, stage_text, stop_mark, tick_mark, units_text, ACCENT, FAILURE, SUCCESS,
};
use super::theme::{self, tokens};
use super::{icons, layout, EditorShell, Pane};

/// The width of the card, in points (`docs/editor/design.md`, "Notifications and progress").
const CARD_WIDTH: f32 = 300.0;

/// The inner margin of the card, in points.
const CARD_MARGIN: f32 = tokens::SPACE_12;

/// The width of the card's content, in points.
const WIDTH: f32 = CARD_WIDTH - 2.0 * CARD_MARGIN;

/// The space between the card and the corner of the Viewport, in points.
const MARGIN: f32 = tokens::SPACE_12;

/// The size of the mark at the left of the title, in points.
const MARK: f32 = tokens::ICON_SIZE;

/// The space between the mark and the title, in points.
const MARK_GAP: f32 = tokens::SPACE_8;

/// The size of the close button, in points.
const CLOSE: f32 = tokens::ICON_SIZE_SMALL;

/// The height of the progress bar, in points.
const BAR_HEIGHT: f32 = tokens::SPACE_4;

/// How long the card says that a task ended well or was cancelled before it goes away.
const KEEP_END: Duration = Duration::from_secs(6);

/// How long the card takes to fade out at the end of [`KEEP_END`].
const FADE: Duration = Duration::from_millis(400);

/// What the user did on the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CardAction {
    /// Cancel the task that runs.
    Cancel,
    /// Hide the card of the task that runs; the status bar still shows it.
    Hide,
    /// Close the card of the end.
    Dismiss,
    /// Show the Console, at the first error.
    ShowConsole,
}

impl EditorShell {
    /// Draws the notification of the task that runs, or of the end of the last one, in the
    /// bottom right corner of the Viewport, or of `area` when the Viewport is too small or
    /// hidden, and does what the user clicked on it.
    pub(super) fn task_notification(&mut self, ctx: &egui::Context, area: Rect) {
        if self.session.task_progress().is_none() {
            self.notification_hidden = false;
        }
        self.expire_task_end();
        let corner = notification_corner(self.viewport.rect, area);
        let action = if let Some(progress) = self.session.task_progress() {
            if self.notification_hidden {
                return;
            }
            card(ctx, corner, 1.0, |ui| running(ui, &progress))
        } else if let Some(end) = self.session.task_end() {
            if let Some(wait) = time_to_next_fade_frame(end) {
                ctx.request_repaint_after(wait);
            }
            card(ctx, corner, end_opacity(end), |ui| ended(ui, end))
        } else {
            None
        };
        match action {
            Some(CardAction::Cancel) => {
                self.session.cancel_task();
            }
            Some(CardAction::Hide) => self.notification_hidden = true,
            Some(CardAction::Dismiss) => self.session.dismiss_task_end(),
            Some(CardAction::ShowConsole) => self.show_first_error(),
            None => {}
        }
    }

    /// Shows the card of the task that runs again, after it was hidden.
    pub(super) fn show_task_notification(&mut self) {
        self.notification_hidden = false;
    }

    /// Forgets an end that went well, or a cancel, once it has been shown long enough. A
    /// failure stays until it is closed.
    fn expire_task_end(&mut self) {
        let Some(end) = self.session.task_end() else {
            return;
        };
        if matches!(end.outcome, Outcome::Failed { .. }) {
            return;
        }
        if end.at.elapsed() >= KEEP_END {
            self.session.dismiss_task_end();
        }
    }

    /// Shows the Console, scrolled to the first error of the task that failed.
    fn show_first_error(&mut self) {
        layout::show_pane(&mut self.tree, Pane::Console);
        let error = self.session.task_end().and_then(|end| match &end.outcome {
            Outcome::Failed { error, .. } => error.clone(),
            _ => None,
        });
        if let Some(error) = error {
            self.console.reveal(format!("game: {}", error.line));
        }
    }
}

/// The bottom right corner for the card: of the Viewport when the card fits in it, or else
/// of `area`.
fn notification_corner(viewport: Rect, area: Rect) -> Pos2 {
    let fits = viewport.is_positive()
        && viewport.width() >= WIDTH + 4.0 * MARGIN
        && viewport.height() >= 180.0;
    let rect = if fits { viewport } else { area };
    rect.right_bottom() - vec2(MARGIN, MARGIN)
}

/// How opaque the card of `end` is: whole, and fading out at the end of [`KEEP_END`] for
/// an end that goes away by itself.
fn end_opacity(end: &TaskEnd) -> f32 {
    if matches!(end.outcome, Outcome::Failed { .. }) {
        return 1.0;
    }
    let left = KEEP_END.saturating_sub(end.at.elapsed());
    (left.as_secs_f32() / FADE.as_secs_f32()).clamp(0.0, 1.0)
}

/// How long until the card of `end` has to be drawn again to fade: until the fading
/// starts, and then every frame of it. `None` for a failure, which does not fade.
fn time_to_next_fade_frame(end: &TaskEnd) -> Option<Duration> {
    if matches!(end.outcome, Outcome::Failed { .. }) {
        return None;
    }
    let left = KEEP_END.saturating_sub(end.at.elapsed());
    let frame = Duration::from_millis(16);
    Some(left.saturating_sub(FADE).max(frame))
}

/// Draws a card with its bottom right corner at `corner`, with `content`, and gives what
/// the user did on it.
fn card(
    ctx: &egui::Context,
    corner: Pos2,
    opacity: f32,
    content: impl FnOnce(&mut Ui) -> Option<CardAction>,
) -> Option<CardAction> {
    let area = egui::Area::new(Id::unique("task_notification"))
        .order(Order::Foreground)
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(corner)
        .constrain(true);
    let shown = area.show(ctx, |ui| {
        ui.multiply_opacity(opacity);
        let frame = egui::Frame::popup(ui.style())
            .inner_margin(Margin::same(CARD_MARGIN as i8))
            .corner_radius(tokens::RADIUS_WINDOW);
        frame.show(ui, |ui| {
            ui.set_width(WIDTH);
            ui.spacing_mut().item_spacing.y = tokens::SPACE_4;
            content(ui)
        })
    });
    shown.inner.inner
}

/// The title row: the mark, drawn by `mark` in its square, the title, and at the right the
/// time and a close button. Gives whether the close button was clicked.
fn title_row(
    ui: &mut Ui,
    mark: impl FnOnce(&Ui, Rect),
    title: &str,
    time: Duration,
    close_hint: &str,
) -> bool {
    let mut closed = false;
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(MARK, MARK), Sense::hover());
        mark(ui, square_at_left(rect, MARK));
        ui.add_space(MARK_GAP - ui.spacing().item_spacing.x);
        ui.label(RichText::new(title).text_style(theme::section()));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            closed = close_button(ui, close_hint);
            let time = RichText::new(clock(time)).font(small_mono()).weak();
            ui.label(time).on_hover_text("Time since it started");
        });
    });
    closed
}

/// Monospace text at the size of small text: times and counts.
fn small_mono() -> egui::FontId {
    egui::FontId::monospace(theme::SMALL_SIZE)
}

/// The icon that closes. Gives whether it was clicked.
fn close_button(ui: &mut Ui, hint: &str) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(CLOSE, CLOSE), Sense::click());
    let colour = if response.hovered() {
        ui.painter().rect_filled(
            rect.expand(tokens::SPACE_2),
            tokens::RADIUS_FIELD,
            tokens::BG_HOVER,
        );
        tokens::TEXT_PRIMARY
    } else {
        tokens::TEXT_SECONDARY
    };
    let font = theme::icon_font(CLOSE, false);
    let painter = ui.painter();
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        icons::CLOSE,
        font,
        colour,
    );
    let response = response.on_hover_text(hint);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hint));
    response.clicked()
}

/// A line under the title, in line with the title.
fn indented(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.add_space(MARK + MARK_GAP - ui.spacing().item_spacing.x);
        ui.vertical(add);
    });
}

/// The card of a task that runs.
fn running(ui: &mut Ui, progress: &Progress) -> Option<CardAction> {
    let mut action = None;
    let mark = |ui: &Ui, rect: Rect| spinner(ui, rect, ACCENT);
    if title_row(ui, mark, stage_text(progress), progress.elapsed, "Hide") {
        action = Some(CardAction::Hide);
    }
    indented(ui, |ui| {
        let detail = match detail_text(progress) {
            Some(compiling) => format!("{}  ·  {compiling}", progress.task.name()),
            None => purpose_text(progress.task).to_owned(),
        };
        ui.add(egui::Label::new(RichText::new(detail).small().weak()).truncate());
        ui.add_space(tokens::SPACE_4);
        let (bar, _) =
            ui.allocate_exact_size(vec2(ui.available_width(), BAR_HEIGHT), Sense::hover());
        progress_bar(ui, bar, progress.units.map(|units| units.fraction()));
        ui.add_space(tokens::SPACE_2);
        if counts_row(ui, progress) {
            action = Some(CardAction::Cancel);
        }
    });
    action
}

/// The units and their share, and Cancel. Gives whether Cancel was clicked.
fn counts_row(ui: &mut Ui, progress: &Progress) -> bool {
    let counts = match progress.units {
        Some(units) => format!("{} units  ·  {}", units_text(units), percent_text(units)),
        None => "Waiting for Cargo's count".to_owned(),
    };
    ui.horizontal(|ui| {
        let counts = ui.label(RichText::new(counts).font(small_mono()).weak());
        counts.on_hover_text(
            "Units of the build, as Cargo plans them: each library, program and build \
             script that it compiles, and each run of a build script",
        );
        let right = Layout::right_to_left(Align::Center);
        let cancel = ui.with_layout(right, |ui| ui.button("Cancel")).inner;
        cancel.on_hover_text("Stop it and the compiler").clicked()
    })
    .inner
}

/// The card of the end of a task.
fn ended(ui: &mut Ui, end: &TaskEnd) -> Option<CardAction> {
    let task = end.task;
    let (title, colour, mark): (String, Color32, fn(&Ui, Rect, Color32)) = match &end.outcome {
        Outcome::Running => ("The game is running".to_owned(), SUCCESS, tick_mark),
        Outcome::Done(_) => (done_title(task).to_owned(), SUCCESS, tick_mark),
        Outcome::Failed { .. } => (format!("{} failed", task.name()), FAILURE, cross_mark),
        Outcome::Cancelled => {
            let title = format!("{} cancelled", task.name());
            (title, tokens::TEXT_SECONDARY, stop_mark)
        }
    };
    let draw_mark = |ui: &Ui, rect: Rect| mark(ui, rect, colour);
    let closed = title_row(ui, draw_mark, &title, end.elapsed, "Close");
    let mut action = closed.then_some(CardAction::Dismiss);
    indented(ui, |ui| {
        if let Some(clicked) = end_body(ui, end) {
            action = Some(clicked);
        }
    });
    action
}

/// The title of a task that is done.
fn done_title(task: Task) -> &'static str {
    match task {
        Task::Build => "Build complete",
        Task::ComponentTypes => "Component types written",
        Task::Play | Task::RunBuild => "The game ended",
    }
}

/// The text under the title of an end, and the buttons of a failure.
fn end_body(ui: &mut Ui, end: &TaskEnd) -> Option<CardAction> {
    match &end.outcome {
        Outcome::Running => {
            let text = "Its window is open. Stop ends it.";
            ui.label(RichText::new(text).small().weak());
            None
        }
        Outcome::Done(message) => {
            ui.add(egui::Label::new(RichText::new(message).small().weak()).wrap());
            None
        }
        Outcome::Cancelled => {
            let text = format!("Stopped after {}.", clock(end.elapsed));
            ui.label(RichText::new(text).small().weak());
            None
        }
        Outcome::Failed { reason, error } => failure(ui, reason, error.as_ref()),
    }
}

/// The body of a failure: the first error in a box, the reason, and the buttons.
fn failure(
    ui: &mut Ui,
    reason: &str,
    error: Option<&crate::cargo_output::FirstError>,
) -> Option<CardAction> {
    if let Some(error) = error {
        let frame = egui::Frame::new()
            .fill(ui.visuals().extreme_bg_color)
            .corner_radius(tokens::RADIUS_FIELD)
            .inner_margin(Margin::symmetric(
                tokens::SPACE_8 as i8,
                tokens::SPACE_6 as i8,
            ));
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            let message = RichText::new(&error.message).font(small_mono());
            ui.add(egui::Label::new(message.color(FAILURE)).wrap());
            if let Some(location) = &error.location {
                ui.label(RichText::new(location).font(small_mono()).weak());
            }
        });
    }
    ui.add(egui::Label::new(RichText::new(reason).small().weak()).wrap());
    ui.add_space(tokens::SPACE_2);
    let mut action = None;
    ui.horizontal(|ui| {
        if ui.button("Show in Console").clicked() {
            action = Some(CardAction::ShowConsole);
        }
        if ui.button("Dismiss").clicked() {
            action = Some(CardAction::Dismiss);
        }
    });
    action
}
