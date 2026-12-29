//! What the event loop of the window does before it sleeps, and with a redraw that arrives.

use std::time::{Duration, Instant};

/// How long a request for a redraw may stay unanswered before the window does without a
/// frame the work that needs no picture.
///
/// The system answers no request while it shows the window no frame. On Wayland a window on
/// another workspace, behind a lock screen or on a display that is off gets no frame
/// callback, and the window library holds the redraw back until one comes (#1693).
pub(super) const UNANSWERED_AFTER: Duration = Duration::from_millis(100);

/// A queued redraw can still arrive after exit was requested and before the GPU is dropped.
pub(super) fn handle_redraw(exiting: bool, draw: impl FnOnce()) {
    if !exiting {
        draw();
    }
}

/// The action to take before the event loop sleeps.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum BeforeWait {
    Exiting,
    Exit,
    /// A redraw was asked for and is overdue: the work that needs no picture runs now.
    WithoutFrame,
    Redraw,
    Wait,
}

/// What the loop knows when it is about to sleep.
#[derive(Debug, Clone, Copy)]
pub(super) struct Waiting {
    /// When the run ends whatever was presented.
    pub deadline: Option<Instant>,
    /// When the next frame is due.
    pub next_redraw: Option<Instant>,
    /// When a redraw was asked for that has not come yet.
    pub asked: Option<Instant>,
}

impl Waiting {
    /// An exit already in progress takes precedence over the deadline, and both over a
    /// redraw that is overdue or due.
    pub fn before_wait(&self, exiting: bool, now: Instant) -> BeforeWait {
        if exiting {
            return BeforeWait::Exiting;
        }
        if self.deadline.is_some_and(|at| now >= at) {
            return BeforeWait::Exit;
        }
        if self.overdue().is_some_and(|at| now >= at) {
            return BeforeWait::WithoutFrame;
        }
        if self.next_redraw.is_some_and(|at| now >= at) {
            return BeforeWait::Redraw;
        }
        BeforeWait::Wait
    }

    /// From when the redraw that was asked for is overdue.
    fn overdue(&self) -> Option<Instant> {
        self.asked.map(|at| at + UNANSWERED_AFTER)
    }

    /// When the loop has to wake without input, if ever. No event of the window is needed
    /// for the work that is due when a redraw stays unanswered.
    pub fn wake(&self) -> Option<Instant> {
        let times = [self.deadline, self.next_redraw, self.overdue()];
        times.into_iter().flatten().min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waiting(deadline: Option<Instant>, next_redraw: Option<Instant>) -> Waiting {
        Waiting {
            deadline,
            next_redraw,
            asked: None,
        }
    }

    #[test]
    fn req_editor_005_exit_stops_redraw_requests_and_repeated_exit() {
        let now = Instant::now();
        let due = Some(now);
        let future = Some(now + Duration::from_secs(1));
        let before = |exiting, deadline, next| waiting(deadline, next).before_wait(exiting, now);
        assert_eq!(before(false, future, future), BeforeWait::Wait);
        assert_eq!(before(false, future, due), BeforeWait::Redraw);
        assert_eq!(before(false, None, None), BeforeWait::Wait);
        assert_eq!(before(false, None, due), BeforeWait::Redraw);
        assert_eq!(before(false, due, due), BeforeWait::Exit);
        assert_eq!(before(true, None, due), BeforeWait::Exiting);
        assert_eq!(before(true, due, due), BeforeWait::Exiting);
    }

    #[test]
    fn req_editor_005_queued_redraws_after_exit_do_not_draw() {
        let mut presented = 0;
        // Two more redraw callbacks arrive before the event loop finishes exiting.
        for _ in 0..5 {
            let exiting = presented >= 3;
            handle_redraw(exiting, || presented += 1);
        }
        assert_eq!(presented, 3);
    }

    // REQ-EDITOR-052, criterion 3
    #[test]
    fn req_editor_052_a_redraw_that_is_not_answered_does_not_hold_the_work_back() {
        let asked = Instant::now();
        let unanswered = |now: Instant, next_redraw| {
            let waiting = Waiting {
                asked: Some(asked),
                ..waiting(None, next_redraw)
            };
            (waiting.before_wait(false, now), waiting.wake())
        };
        // The answer may still come: the loop sleeps until it is overdue, with no input.
        let soon = asked + UNANSWERED_AFTER / 2;
        let overdue = asked + UNANSWERED_AFTER;
        assert_eq!(unanswered(soon, None), (BeforeWait::Wait, Some(overdue)));
        // Then the work runs without a frame, whether or not another frame is due.
        assert_eq!(unanswered(overdue, None).0, BeforeWait::WithoutFrame);
        assert_eq!(unanswered(overdue, Some(soon)).0, BeforeWait::WithoutFrame);
        // An exit and the end of the run come first.
        let ending = Waiting {
            asked: Some(asked),
            ..waiting(Some(overdue), None)
        };
        assert_eq!(ending.before_wait(false, overdue), BeforeWait::Exit);
        assert_eq!(ending.before_wait(true, overdue), BeforeWait::Exiting);
        // Nothing asked: an idle window sleeps until input.
        assert_eq!(waiting(None, None).wake(), None);
        assert_eq!(
            waiting(None, None).before_wait(false, overdue),
            BeforeWait::Wait
        );
    }
}
