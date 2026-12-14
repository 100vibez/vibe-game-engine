//! The open toasts, stacked at the bottom right over the panes, the newest at the bottom
//! next to the status bar (REQ-EDITOR-152, REQ-EDITOR-153).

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

/// Draws the open toasts of `session` above `status_top` and gives what was done on them.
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
    let corner = pos2(ctx.content_rect().right() - EDGE, status_top - EDGE);
    let area = egui::Area::new(Id::unique("toasts"))
        .order(Order::Foreground)
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(corner)
        .constrain(true);
    area.show(ctx, |ui| {
        ui.spacing_mut().item_spacing.y = tokens::SPACE_8;
        let mut actions = Vec::new();
        for posted in shown {
            let (action, hovered) = ui
                .scope(|ui| {
                    ui.multiply_opacity(opacity(posted, now));
                    let (action, rect) = toast_card::card(ui, posted);
                    (action, ui.rect_contains_pointer(rect))
                })
                .inner;
            actions.extend(action);
            if hovered {
                actions.push(NoticeAction::Keep(posted.id));
            }
        }
        actions
    })
    .inner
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
