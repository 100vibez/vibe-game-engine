//! Scrolling down pauses a level, but the scrolling that goes on after Resume does not
//! (REQ-DEMO-004, criterion 2; ADR-0167).
//!
//! A touchpad keeps scrolling by itself for a while after the fingers leave it (momentum).
//! The window reports that as more of the gesture, with no mark of its own, and it flows
//! without a gap. So after Resume every scroll is ignored until none has come for [`QUIET`]:
//! the stream is then over. After the gap a wheel counts at once, and a touchpad from the
//! start of its next gesture. A gesture begun during the momentum is ignored until it stops.

use std::time::Duration;

use vibe_engine::core::{ScrollUnit, TouchPhase, WindowReport};
use vibe_engine::ecs::EventReader;
use vibe_engine::prelude::*;

use crate::mode::Mode;

/// How long no scroll must come before the scrolling after Resume is over.
pub const QUIET: Duration = Duration::from_millis(120);

/// What the guard knows of the scrolls. A resource.
#[derive(Default)]
pub(crate) struct ScrollGuard {
    /// The mode in the last frame, to see Resume.
    was: Mode,
    /// Scrolls are ignored, from Resume until a gap of `QUIET`.
    ignoring: bool,
    /// After the gap, a touchpad counts from its next `Started`.
    wants_start: bool,
    /// When the last scroll came.
    last: Duration,
}
vibe_engine::resource!(ScrollGuard);

impl ScrollGuard {
    /// Whether the scrolls of this frame, at `now`, scroll down in a way that pauses.
    fn scrolled_down(&mut self, now: Duration, mode: Mode, scrolls: &[Scroll]) -> bool {
        if self.was == Mode::Paused && mode == Mode::Playing {
            self.ignoring = true;
        }
        self.was = mode;
        let mut down = false;
        for scroll in scrolls {
            self.end_if_quiet(now);
            self.last = now;
            down |= self.counts(scroll) && scroll.y < 0.0;
        }
        self.end_if_quiet(now);
        down
    }

    fn end_if_quiet(&mut self, now: Duration) {
        if self.ignoring && now.saturating_sub(self.last) >= QUIET {
            self.ignoring = false;
            self.wants_start = true;
        }
    }

    fn counts(&mut self, scroll: &Scroll) -> bool {
        if self.ignoring {
            return false;
        }
        if scroll.unit == ScrollUnit::Lines || scroll.phase == TouchPhase::Started {
            self.wants_start = false;
        }
        !self.wants_start
    }
}

/// One scroll of the window.
struct Scroll {
    y: f32,
    unit: ScrollUnit,
    phase: TouchPhase,
}

/// Whether the player scrolled down in this frame in a way that pauses.
pub(crate) fn scrolled_down(
    reports: &mut EventReader<WindowReport>,
    guard: &mut ScrollGuard,
    time: &Time,
    mode: Mode,
) -> bool {
    let scrolls: Vec<Scroll> = reports
        .read()
        .filter_map(|report| match *report {
            WindowReport::Scrolled { y, unit, phase, .. } => Some(Scroll { y, unit, phase }),
            _ => None,
        })
        .collect();
    guard.scrolled_down(time.elapsed(), mode, &scrolls)
}
