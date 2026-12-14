//! The pieces that the notification of a task, the status bar and the Play button draw
//! alike (REQ-EDITOR-084): the colours of a task, a spinner, a progress bar, the marks of
//! an end, and the texts of the time and of the units.

use std::time::Duration;

use egui::{pos2, vec2, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Ui};

use crate::session::{Progress, Task, Units};

/// The colour of work that runs: the spinner and the bar.
pub(super) const ACCENT: Color32 = Color32::from_rgb(66, 150, 245);

/// The colour of an end that went well, as the toolbar's "Playing".
pub(super) const SUCCESS: Color32 = Color32::from_rgb(76, 175, 80);

/// The colour of a failure.
pub(super) const FAILURE: Color32 = Color32::from_rgb(239, 83, 80);

/// How long the interface waits before it draws the next frame of an animation. Not at
/// once: an editor that is tested settles between frames.
const ANIMATION_FRAME: Duration = Duration::from_millis(16);

/// Turns a second of the spinner, in radians.
const SPINNER_SPEED: f32 = std::f32::consts::TAU * 1.1;

/// The part of the bar that moves while the units are not known.
const SLIDER_PART: f32 = 0.28;

/// Asks for the next frame of an animation.
pub(super) fn animate(ui: &Ui) {
    ui.ctx().request_repaint_after(ANIMATION_FRAME);
}

/// Draws a spinner in `rect`: a faint ring and an arc of a quarter that turns.
pub(super) fn spinner(ui: &Ui, rect: Rect, colour: Color32) {
    let radius = rect.width().min(rect.height()) * 0.5 - 1.5;
    let centre = rect.center();
    let painter = ui.painter();
    let ring = Stroke::new(2.0, colour.gamma_multiply(0.22));
    painter.circle_stroke(centre, radius, ring);
    let start = ui.input(|input| input.time) as f32 * SPINNER_SPEED;
    let points = arc(
        centre,
        radius,
        start,
        start + std::f32::consts::FRAC_PI_2 * 1.2,
    );
    painter.add(Shape::line(points, Stroke::new(2.0, colour)));
    animate(ui);
}

/// The points of an arc from the angle `from` to `to`, in radians.
fn arc(centre: Pos2, radius: f32, from: f32, to: f32) -> Vec<Pos2> {
    const POINTS: usize = 16;
    (0..=POINTS)
        .map(|i| {
            let angle = from + (to - from) * i as f32 / POINTS as f32;
            centre + radius * vec2(angle.cos(), angle.sin())
        })
        .collect()
}

/// Draws a progress bar in `rect`: full to `part`, or, without one, a piece that slides
/// from left to right, for work whose amount is not known.
pub(super) fn progress_bar(ui: &Ui, rect: Rect, part: Option<f32>) {
    let painter = ui.painter();
    let round = CornerRadius::same((rect.height() * 0.5) as u8);
    painter.rect_filled(rect, round, ui.visuals().extreme_bg_color);
    let filled = match part {
        Some(part) => {
            let width = rect.width() * part.clamp(0.0, 1.0);
            Rect::from_min_size(rect.min, vec2(width, rect.height()))
        }
        None => {
            let time = ui.input(|input| input.time) as f32;
            let phase = (time * 0.7).fract();
            let width = rect.width() * SLIDER_PART;
            let left = rect.left() - width + (rect.width() + width) * phase;
            animate(ui);
            Rect::from_x_y_ranges(left..=left + width, rect.y_range()).intersect(rect)
        }
    };
    if filled.width() > 0.5 {
        painter.rect_filled(filled, round, ACCENT);
    }
}

/// The mark of an end that went well: a tick in a disc of `colour`.
pub(super) fn tick_mark(ui: &Ui, rect: Rect, colour: Color32) {
    let (centre, radius) = disc(ui, rect, colour);
    let points = vec![
        centre + radius * vec2(-0.45, 0.02),
        centre + radius * vec2(-0.12, 0.34),
        centre + radius * vec2(0.46, -0.30),
    ];
    let stroke = Stroke::new(radius * 0.22, Color32::WHITE);
    ui.painter().add(Shape::line(points, stroke));
}

/// The mark of a failure: a cross in a disc of `colour`.
pub(super) fn cross_mark(ui: &Ui, rect: Rect, colour: Color32) {
    let (centre, radius) = disc(ui, rect, colour);
    let arm = radius * 0.36;
    let stroke = Stroke::new(radius * 0.22, Color32::WHITE);
    let painter = ui.painter();
    painter.line_segment([centre + vec2(-arm, -arm), centre + vec2(arm, arm)], stroke);
    painter.line_segment([centre + vec2(-arm, arm), centre + vec2(arm, -arm)], stroke);
}

/// The mark of work that was stopped: a bar in a disc of `colour`.
pub(super) fn stop_mark(ui: &Ui, rect: Rect, colour: Color32) {
    let (centre, radius) = disc(ui, rect, colour);
    let arm = radius * 0.42;
    let stroke = Stroke::new(radius * 0.22, Color32::WHITE);
    let ends = [centre + vec2(-arm, 0.0), centre + vec2(arm, 0.0)];
    ui.painter().line_segment(ends, stroke);
}

/// Fills the disc in `rect` with `colour`, and gives its centre and radius.
fn disc(ui: &Ui, rect: Rect, colour: Color32) -> (Pos2, f32) {
    let centre = rect.center();
    let radius = rect.width().min(rect.height()) * 0.5;
    ui.painter().circle_filled(centre, radius, colour);
    (centre, radius)
}

/// The square of `size` points at the left of `rect`, centred on its height.
pub(super) fn square_at_left(rect: Rect, size: f32) -> Rect {
    Rect::from_center_size(
        pos2(rect.left() + size * 0.5, rect.center().y),
        vec2(size, size),
    )
}

/// A time as a clock shows it: `0:07`, `12:40`, `1:02:03`.
#[must_use]
pub(super) fn clock(time: Duration) -> String {
    let seconds = time.as_secs();
    let (hours, minutes, seconds) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

/// The units as `312 / 392`.
#[must_use]
pub(super) fn units_text(units: Units) -> String {
    format!("{} / {}", units.done, units.planned)
}

/// The percentage of the units that are done, as `80%`.
#[must_use]
pub(super) fn percent_text(units: Units) -> String {
    format!("{:.0}%", (units.fraction() * 100.0).floor())
}

/// What the task does now, in a few words: the stage, or that Cargo waits for a lock.
#[must_use]
pub(super) fn stage_text(progress: &Progress) -> &'static str {
    if progress.waiting {
        "Waiting for another build to finish"
    } else {
        progress.stage.text()
    }
}

/// What the stage works on, when it is known: the units that Cargo compiles now, the first
/// two with the number of the others.
#[must_use]
pub(super) fn detail_text(progress: &Progress) -> Option<String> {
    if progress.compiling.is_empty() {
        return None;
    }
    let names = &progress.compiling;
    let shown = names.iter().take(2).map(String::as_str);
    let mut text = shown.collect::<Vec<_>>().join(", ");
    if names.len() > 2 {
        text.push_str(&format!(" and {} more", names.len() - 2));
    }
    Some(text)
}

/// What the task is for, in a line, for when the stage has nothing more to say.
#[must_use]
pub(super) fn purpose_text(task: Task) -> &'static str {
    match task {
        Task::Play => "Playing the open scene in a window of its own",
        Task::ComponentTypes => "Reading the component types of the game",
        Task::Build => "Making the build in Build/",
        Task::RunBuild => "Running the game of the build",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Stage;

    #[test]
    fn req_editor_084_the_time_reads_as_a_clock() {
        assert_eq!(clock(Duration::from_millis(7_400)), "0:07");
        assert_eq!(clock(Duration::from_secs(12 * 60 + 40)), "12:40");
        assert_eq!(clock(Duration::from_secs(3723)), "1:02:03");
    }

    #[test]
    fn req_editor_085_units_and_names_read_as_text() {
        let units = Units {
            done: 312,
            planned: 392,
        };
        assert_eq!(units_text(units), "312 / 392");
        assert_eq!(percent_text(units), "79%");
        let mut progress = Progress {
            task: Task::Play,
            stage: Stage::Compiling,
            elapsed: Duration::ZERO,
            units: Some(units),
            compiling: ["a", "b", "c", "d"].map(str::to_owned).to_vec(),
            waiting: false,
        };
        assert_eq!(detail_text(&progress).as_deref(), Some("a, b and 2 more"));
        assert_eq!(stage_text(&progress), "Compiling the game");
        progress.waiting = true;
        assert_eq!(stage_text(&progress), "Waiting for another build to finish");
        progress.compiling.clear();
        assert_eq!(detail_text(&progress), None);
        assert_eq!(purpose_text(Task::Build), "Making the build in Build/");
    }
}
