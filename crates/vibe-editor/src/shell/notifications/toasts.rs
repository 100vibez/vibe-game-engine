//! The open toasts, stacked at the bottom right over the panes, the newest at the bottom
//! next to the status bar (REQ-EDITOR-152, REQ-EDITOR-153); a new one slides in from the
//! right (REQ-EDITOR-194).

use std::time::{Duration, Instant};

use egui::{pos2, Align2, Id, Order};

use crate::session::{EditorSession, PostedToast};

use super::super::theme::tokens;
use super::{toast_card, NoticeAction};

/// The most toasts shown at once; older open ones wait in the list of the bell.
const MAX_SHOWN: usize = 4;

/// The space between the stack and the right edge of the window, and between the stack and
/// the status bar, in points.
const EDGE: f32 = tokens::SPACE_8;

/// How long a toast takes to fade out before it closes.
const FADE: Duration = Duration::from_millis(300);

/// How long the interface waits before it draws the next frame of a fade.
const FADE_FRAME: Duration = Duration::from_millis(16);

/// How long a new toast takes to slide in from the right edge of the window, and the
/// toasts above it to make room (REQ-EDITOR-194).
pub(super) const SLIDE: f32 = 0.15;

/// Draws the open toasts of `session` above `status_top` and gives what was done on them.
/// Each toast is a layer of its own: a new one slides in from the right, and the older ones
/// move up to make room for it.
pub(super) fn show(
    ctx: &egui::Context,
    session: &EditorSession,
    status_top: f32,
    now: Instant,
) -> Vec<NoticeAction> {
    let open: Vec<&PostedToast> = session.open_toasts().collect();
    let shown = &open[open.len().saturating_sub(MAX_SHOWN)..];
    if shown.is_empty() {
        return Vec::new();
    }
    if let Some(wait) = next_frame(shown, now) {
        ctx.request_repaint_after(wait);
    }
    let right = ctx.content_rect().right() - EDGE;
    let mut bottom = status_top - EDGE;
    let mut actions = Vec::new();
    // The newest at the bottom, next to the status bar.
    for posted in shown.iter().rev() {
        let id = Id::unique(("toast", posted.id));
        let y = ctx.animate_value_with_time(id.with("y"), bottom, SLIDE);
        let x = right + slide_offset(ctx, id);
        let area = egui::Area::new(id)
            .order(Order::Foreground)
            .pivot(Align2::RIGHT_BOTTOM)
            .fixed_pos(pos2(x, y))
            .constrain(false);
        let shown = area.show(ctx, |ui| {
            ui.multiply_opacity(opacity(posted, now));
            let (action, rect) = toast_card::card(ui, posted);
            (action, ui.rect_contains_pointer(rect))
        });
        let (action, hovered) = shown.inner;
        actions.extend(action);
        if hovered {
            actions.push(NoticeAction::Keep(posted.id));
        }
        bottom -= shown.response.rect.height() + tokens::SPACE_8;
    }
    actions
}

/// How far right of its place the toast `id` is: the width of a toast and the edge when it
/// is first seen, and nothing [`SLIDE`] seconds later, easing out. The first frame of a
/// toast only measures it, unseen, so its slide starts with the frame after.
fn slide_offset(ctx: &egui::Context, id: Id) -> f32 {
    let full = toast_card::WIDTH + EDGE;
    if egui::AreaState::load(ctx, id).is_none() {
        ctx.request_repaint();
        return full;
    }
    let time = ctx.input(|input| input.time);
    let first = ctx.data_mut(|data| *data.get_temp_mut_or_insert_with(id.with("in"), || time));
    let progress = slide_progress((time - first) as f32);
    if progress < 1.0 {
        ctx.request_repaint();
    }
    (1.0 - progress) * full
}

/// How far a toast has slid in `elapsed` seconds after it was first drawn: from 0 to 1 over
/// [`SLIDE`], fast at first and slow at the end (a cubic ease-out).
fn slide_progress(elapsed: f32) -> f32 {
    let t = (elapsed / SLIDE).clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// How opaque `toast` is at `now`: whole, and fading out over [`FADE`] before it closes.
fn opacity(toast: &PostedToast, now: Instant) -> f32 {
    let Some(closes_at) = toast.closes_at else {
        return 1.0;
    };
    let left = closes_at.saturating_duration_since(now);
    (left.as_secs_f32() / FADE.as_secs_f32()).clamp(0.0, 1.0)
}

/// How long until a toast of `shown` has to be drawn again: when its fade starts, and then
/// every frame of it. `None` when all of them stay.
fn next_frame(shown: &[&PostedToast], now: Instant) -> Option<Duration> {
    let waits = shown.iter().filter_map(|toast| toast.closes_at).map(|at| {
        let left = at.saturating_duration_since(now);
        left.saturating_sub(FADE).max(FADE_FRAME)
    });
    waits.min()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_editor_194_a_toast_slides_in_over_150_ms() {
        assert_eq!(slide_progress(0.0), 0.0);
        assert!(slide_progress(0.05) > 0.5, "fast at first");
        assert!(slide_progress(0.1) < 1.0);
        assert_eq!(slide_progress(SLIDE), 1.0);
        assert_eq!(slide_progress(1.0), 1.0);
    }
}
