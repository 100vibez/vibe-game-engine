//! The pieces that the status bar, its list of tasks, the toasts and the buttons of the top
//! bar draw alike (REQ-EDITOR-084, REQ-EDITOR-150): the colours of a task, a spinner, a
//! progress bar, the marks of the states of a toast, and the texts of the units.

use std::time::Duration;

use egui::{vec2, Align2, Color32, CornerRadius, Pos2, Rect, Shape, Stroke, Ui};

use crate::session::{ToastLevel, Units};

use super::icons;
use super::theme::{self, tokens};

/// The colour of work that runs: the spinner and the bar.
pub(super) const ACCENT: Color32 = tokens::ACCENT;

/// The colour of an end that went well.
pub(super) const SUCCESS: Color32 = tokens::STATE_SUCCESS;

/// The colour of a failure.
pub(super) const FAILURE: Color32 = tokens::STATE_ERROR;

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
    painter.rect_filled(rect, round, tokens::BG_HOVER);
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

/// The colour of the state of a toast.
#[must_use]
pub(super) fn level_colour(level: ToastLevel) -> Color32 {
    match level {
        ToastLevel::Success => SUCCESS,
        ToastLevel::Info => tokens::TEXT_SECONDARY,
        ToastLevel::Warning => tokens::STATE_WARNING,
        ToastLevel::Error => FAILURE,
    }
}

/// The filled icon of the state of a toast.
#[must_use]
pub(super) fn level_icon(level: ToastLevel) -> char {
    match level {
        ToastLevel::Success => icons::SUCCESS,
        ToastLevel::Info => icons::INFO,
        ToastLevel::Warning => icons::WARNING,
        ToastLevel::Error => icons::ERROR,
    }
}

/// Draws the filled icon of the state `level` in its colour, as large as `rect`, centred
/// in it.
pub(super) fn level_mark(ui: &Ui, rect: Rect, level: ToastLevel) {
    let size = rect.width().min(rect.height());
    let font = theme::icon_font(size, true);
    let painter = ui.painter();
    let (glyph, colour) = (level_icon(level), level_colour(level));
    painter.text(rect.center(), Align2::CENTER_CENTER, glyph, font, colour);
}

/// The units as `312 / 392`.
#[must_use]
pub(super) fn units_text(units: Units) -> String {
    format!("{} / {}", units.done, units.planned)
}

/// The part of a task that is done, from 0 to 1, as a percentage: `80%`.
#[must_use]
pub(super) fn percent_text(part: f32) -> String {
    format!("{:.0}%", (part * 100.0).floor())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_085_units_read_as_text() {
        let units = Units {
            done: 312,
            planned: 392,
        };
        assert_eq!(units_text(units), "312 / 392");
        assert_eq!(percent_text(units.fraction()), "79%");
    }
}
